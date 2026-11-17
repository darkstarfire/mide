//! PoC (opção b do checkpoint 1): XComposite + GLX_EXT_texture_from_pixmap.
//!
//! Alternativa ao caminho EGL quando o driver não importa o pixmap (ex.: sem DRI3):
//! 1. a janela-fonte ARGB é redirecionada e o pixmap de conteúdo é obtido com
//!    `XCompositeNameWindowPixmap` (sem `XGetImage`);
//! 2. o pixmap vira `GLXPixmap` com um fbconfig de alfa (`glXCreatePixmap`);
//! 3. `glXBindTexImageEXT` liga o pixmap a uma textura, e um quad em pipeline fixa
//!    (GL 2.1, sem shaders) a desenha com blend pré-multiplicado;
//! 4. o framebuffer é lido de volta para conferir a transparência.
//!
//! Ao contrário de `poc_xcomposite`, esta versão NÃO recusa renderização por software:
//! o objetivo é medir se o caminho GLX funciona (inclusive no llvmpipe). A decisão de
//! produto (recusar sem GL de hardware) continua valendo para o mide.
//!
//! Usado pelo `poc_xcomposite` quando o servidor não tem DRI3 (ou com `--glx`).
//! Retorna Ok(true) se todas as checagens passarem.

use std::ffi::{c_char, c_int, c_ulong, c_void, CStr, CString};
use std::thread;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::xproto::{
    ColormapAlloc, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, Rectangle, WindowClass,
};
use x11rb::xcb_ffi::XCBConnection;

type Display = c_void;
type GlxFbConfig = *mut c_void;
type GlxContext = *mut c_void;
pub(crate) type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Layout de `XVisualInfo` (Xutil.h), só os campos que usamos.
#[repr(C)]
struct XVisualInfo {
    visual: *mut c_void,
    visualid: c_ulong,
    screen: c_int,
    depth: c_int,
    class: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
    colormap_size: c_int,
    bits_per_rgb: c_int,
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut Display;
    fn XFlush(dpy: *mut Display) -> c_int;
    fn XFree(p: *mut c_void) -> c_int;
}

#[link(name = "GL")]
unsafe extern "C" {
    fn glXGetProcAddressARB(name: *const u8) -> *const c_void;
    fn glXQueryExtensionsString(dpy: *mut Display, screen: c_int) -> *const c_char;
    fn glXGetClientString(dpy: *mut Display, name: c_int) -> *const c_char;
    fn glXChooseFBConfig(dpy: *mut Display, screen: c_int, attribs: *const c_int, n: *mut c_int) -> *mut GlxFbConfig;
    fn glXGetFBConfigAttrib(dpy: *mut Display, cfg: GlxFbConfig, attribute: c_int, value: *mut c_int) -> c_int;
    fn glXGetVisualFromFBConfig(dpy: *mut Display, cfg: GlxFbConfig) -> *mut XVisualInfo;
    fn glXCreateNewContext(dpy: *mut Display, cfg: GlxFbConfig, render_type: c_int, share: GlxContext, direct: c_int) -> GlxContext;
    fn glXCreateWindow(dpy: *mut Display, cfg: GlxFbConfig, win: c_ulong, attribs: *const c_int) -> c_ulong;
    fn glXCreatePixmap(dpy: *mut Display, cfg: GlxFbConfig, pixmap: c_ulong, attribs: *const c_int) -> c_ulong;
    fn glXMakeContextCurrent(dpy: *mut Display, draw: c_ulong, read: c_ulong, ctx: GlxContext) -> c_int;
    fn glXSwapBuffers(dpy: *mut Display, drawable: c_ulong);
}

// Constantes GLX (1.3 e GLX_EXT_texture_from_pixmap).
const GLX_EXTENSIONS: c_int = 0x3;
const GLX_X_RENDERABLE: c_int = 0x8012;
const GLX_DRAWABLE_TYPE: c_int = 0x8010;
const GLX_RENDER_TYPE: c_int = 0x8011;
const GLX_X_VISUAL_TYPE: c_int = 0x22;
const GLX_RGBA_BIT: c_int = 0x0001;
const GLX_RGBA_TYPE: c_int = 0x8014;
const GLX_WINDOW_BIT: c_int = 0x0001;
const GLX_PIXMAP_BIT: c_int = 0x0002;
const GLX_TRUE_COLOR: c_int = 0x8002;
const GLX_RED_SIZE: c_int = 8;
const GLX_GREEN_SIZE: c_int = 9;
const GLX_BLUE_SIZE: c_int = 10;
const GLX_ALPHA_SIZE: c_int = 11;
const GLX_DOUBLEBUFFER: c_int = 5;
const GLX_BIND_TO_TEXTURE_RGBA_EXT: c_int = 0x20D1;
const GLX_BIND_TO_TEXTURE_TARGETS_EXT: c_int = 0x20D3;
const GLX_TEXTURE_2D_BIT_EXT: c_int = 0x0002;
const GLX_Y_INVERTED_EXT: c_int = 0x20D4;
const GLX_TEXTURE_FORMAT_EXT: c_int = 0x20D5;
const GLX_TEXTURE_TARGET_EXT: c_int = 0x20D6;
const GLX_TEXTURE_2D_EXT: c_int = 0x20DC;
const GLX_TEXTURE_FORMAT_RGBA_EXT: c_int = 0x20D9;
const GLX_FRONT_LEFT_EXT: c_int = 0x20DE;

type FnBindTexImage = unsafe extern "C" fn(*mut Display, c_ulong, c_int, *const c_int);
type FnReleaseTexImage = unsafe extern "C" fn(*mut Display, c_ulong, c_int);

// ---------------------------------------------------------------- GL 2.1 de compatibilidade

const GL_PROJECTION: u32 = 0x1701;
const GL_MODELVIEW: u32 = 0x1700;

type GlMatrixMode = unsafe extern "C" fn(u32);
type GlLoadIdentity = unsafe extern "C" fn();
type GlOrtho = unsafe extern "C" fn(f64, f64, f64, f64, f64, f64);
type GlBegin = unsafe extern "C" fn(u32);
type GlEnd = unsafe extern "C" fn();
type GlTexCoord2f = unsafe extern "C" fn(f32, f32);
type GlVertex2f = unsafe extern "C" fn(f32, f32);

struct Compat {
    matrix_mode: GlMatrixMode,
    load_identity: GlLoadIdentity,
    ortho: GlOrtho,
    begin: GlBegin,
    end: GlEnd,
    tex_coord: GlTexCoord2f,
    vertex: GlVertex2f,
}

/// Converte uma string C da GLX (pode ser nula) em `String`.
fn le_string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

/// Ponteiro de função pelo `glXGetProcAddressARB` (GLX e GL).
fn glx_proc(name: &str) -> *const c_void {
    let c = CString::new(name).expect("nome sem NUL");
    unsafe { glXGetProcAddressARB(c.as_ptr() as *const u8) }
}

impl Compat {
    fn load() -> Res<Compat> {
        fn get<T>(name: &str) -> Res<T> {
            let p = glx_proc(name);
            if p.is_null() {
                return Err(format!("função GL {name} ausente").into());
            }
            // SAFETY: T é um ponteiro de função com a assinatura da especificação GL 2.1.
            Ok(unsafe { std::mem::transmute_copy::<*const c_void, T>(&p) })
        }
        Ok(Compat {
            matrix_mode: get("glMatrixMode")?,
            load_identity: get("glLoadIdentity")?,
            ortho: get("glOrtho")?,
            begin: get("glBegin")?,
            end: get("glEnd")?,
            tex_coord: get("glTexCoord2f")?,
            vertex: get("glVertex2f")?,
        })
    }
}

const SRC_LEFT: u32 = 0x8080_4020;
const SRC_RIGHT: u32 = 0xFF00_00FF;
const SRC_LEFT_LATER: u32 = 0xFF00_FF00;
const WIN_W: u16 = 320;
const WIN_H: u16 = 240;

pub fn run(frames: u32) -> Res<bool> {

    // X: conexão XCB (janelas, composite) e Display Xlib (GLX).
    let (conn, screen_num) = XCBConnection::connect(None)?;
    let screen = conn.setup().roots[screen_num].clone();
    let dri3 = conn.query_extension(b"DRI3")?.reply()?.present;
    println!("DRI3 no servidor: {}", if dri3 { "sim" } else { "não (é o caso do fallback)" });
    conn.composite_query_version(0, 4)?.reply()?;

    let xdpy = unsafe { XOpenDisplay(std::ptr::null()) };
    if xdpy.is_null() {
        return Err("XOpenDisplay falhou".into());
    }
    let screen_glx = screen_num as c_int;
    // 1. Verifica a extensão pela string do servidor/vendor.
    let ext_servidor = le_string(unsafe { glXQueryExtensionsString(xdpy, screen_glx) });
    let ext_cliente = le_string(unsafe { glXGetClientString(xdpy, GLX_EXTENSIONS) });
    let tem = |s: &str| s.split_whitespace().any(|e| e == "GLX_EXT_texture_from_pixmap");
    println!("GLX_EXT_texture_from_pixmap: servidor={} cliente={}", tem(&ext_servidor), tem(&ext_cliente));
    if !tem(&ext_servidor) && !tem(&ext_cliente) {
        return Err("GLX_EXT_texture_from_pixmap não disponível (glXQueryExtensionsString e glXGetClientString)".into());
    }

    // fbconfig com alfa, que pode virar textura e janela (double buffer).
    let attribs = [
        GLX_X_RENDERABLE, 1,
        GLX_DRAWABLE_TYPE, GLX_WINDOW_BIT | GLX_PIXMAP_BIT,
        GLX_RENDER_TYPE, GLX_RGBA_BIT,
        GLX_X_VISUAL_TYPE, GLX_TRUE_COLOR,
        GLX_RED_SIZE, 8, GLX_GREEN_SIZE, 8, GLX_BLUE_SIZE, 8, GLX_ALPHA_SIZE, 8,
        GLX_DOUBLEBUFFER, 1,
        GLX_BIND_TO_TEXTURE_RGBA_EXT, 1,
        GLX_BIND_TO_TEXTURE_TARGETS_EXT, GLX_TEXTURE_2D_BIT_EXT,
        0,
    ];
    let mut n: c_int = 0;
    let cfgs = unsafe { glXChooseFBConfig(xdpy, screen_glx, attribs.as_ptr(), &mut n) };
    if cfgs.is_null() || n <= 0 {
        return Err("nenhum fbconfig com alfa que sirva de textura".into());
    }
    // Primeiro fbconfig cujo visual tem 32 bits (com alfa). Mesa às vezes lista
    // configs de 24 bits antes, mesmo pedindo alfa.
    let mut picked: Option<(GlxFbConfig, u32, c_int)> = None;
    for i in 0..n as usize {
        let cfg = unsafe { *cfgs.add(i) };
        let vi = unsafe { glXGetVisualFromFBConfig(xdpy, cfg) };
        if vi.is_null() {
            continue;
        }
        let (visual_id, depth) = unsafe { ((*vi).visualid as u32, (*vi).depth) };
        unsafe { XFree(vi as *mut c_void) };
        if depth == 32 {
            let mut y: c_int = 0;
            unsafe { glXGetFBConfigAttrib(xdpy, cfg, GLX_Y_INVERTED_EXT, &mut y) };
            picked = Some((cfg, visual_id, y));
            break;
        }
    }
    unsafe { XFree(cfgs as *mut c_void) };
    let Some((cfg, visual_id, y_inverted)) = picked else {
        return Err("nenhum fbconfig com visual de 32 bits (alfa)".into());
    };
    let depth = 32;
    println!("fbconfig: visual 0x{visual_id:x}, depth {depth}, Y invertido: {}", y_inverted != 0);

    // Janelas e pixmap de conteúdo, com o visual do fbconfig.
    let colormap = conn.generate_id()?;
    conn.create_colormap(ColormapAlloc::NONE, colormap, screen.root, visual_id)?.check()?;
    let src = conn.generate_id()?;
    conn.create_window(
        32, src, screen.root, 40, 40, WIN_W, WIN_H, 0, WindowClass::INPUT_OUTPUT, visual_id,
        &CreateWindowAux::new().background_pixel(0).border_pixel(0).colormap(colormap).event_mask(EventMask::EXPOSURE),
    )?.check()?;
    conn.map_window(src)?.check()?;
    // Round-trip: a janela precisa estar mapeada e visível antes da redireção/NameWindowPixmap.
    let wa = conn.get_window_attributes(src)?.reply()?;
    println!("diagnóstico: janela de origem map_state={:?}", wa.map_state);
    let redirect = match conn.composite_redirect_window(src, Redirect::MANUAL)?.check() {
        Ok(()) => Redirect::MANUAL,
        Err(e) => {
            println!("redireção Manual recusada ({e}); usando Automatic só para este teste");
            conn.composite_redirect_window(src, Redirect::AUTOMATIC)?.check()?;
            Redirect::AUTOMATIC
        }
    };
    let src_pixmap = conn.generate_id()?;
    conn.composite_name_window_pixmap(src, src_pixmap)?.check()?;
    let pm = conn.get_geometry(src_pixmap)?.reply()?;
    println!("pixmap de conteúdo {}x{} depth {}", pm.width, pm.height, pm.depth);
    let gc = conn.generate_id()?;
    conn.create_gc(gc, src, &CreateGCAux::new().foreground(SRC_LEFT))?;
    fill_halves(&conn, src, gc, SRC_LEFT, SRC_RIGHT)?;
    // Diagnóstico (não é caminho de desenho): o pixel de origem como o servidor o guarda.
    // Em ZPixmap 32 bits a ordem é B, G, R, A.
    let img = conn
        .get_image(x11rb::protocol::xproto::ImageFormat::Z_PIXMAP, src_pixmap, 10, 10, 1, 1, !0)?
        .reply()?;
    println!("diagnóstico: pixel de origem no servidor (B,G,R,A) = {:02x?}", &img.data[..4.min(img.data.len())]);

    let dst = conn.generate_id()?;
    conn.create_window(
        32, dst, screen.root, 400, 40, WIN_W, WIN_H, 0, WindowClass::INPUT_OUTPUT, visual_id,
        &CreateWindowAux::new().background_pixel(0).border_pixel(0).colormap(colormap),
    )?.check()?;
    conn.map_window(dst)?.check()?;
    // Round-trip: o servidor já tem as janelas antes do GLX usá-las.
    conn.get_geometry(dst)?.reply()?;
    conn.get_geometry(src_pixmap)?.reply()?;

    // Contexto GLX (perfil de compatibilidade, sem atributos de versão) e drawables.
    let ctx = unsafe { glXCreateNewContext(xdpy, cfg, GLX_RGBA_TYPE, std::ptr::null_mut(), 1) };
    if ctx.is_null() {
        return Err("glXCreateNewContext falhou".into());
    }
    let glx_win = unsafe { glXCreateWindow(xdpy, cfg, dst as c_ulong, std::ptr::null()) };
    if unsafe { glXMakeContextCurrent(xdpy, glx_win, glx_win, ctx) } == 0 {
        return Err("glXMakeContextCurrent falhou".into());
    }
    unsafe { XFlush(xdpy) };

    gl::load_with(|s| glx_proc(s));
    let version = gl_string(gl::VERSION);
    let renderer = gl_string(gl::RENDERER);
    println!("GL: {version} | {renderer}");
    match gl_version(&version) {
        Some((ma, mi)) if (ma, mi) >= (2, 1) => {}
        _ => return Err(format!("{}OpenGL {version} abaixo do mínimo 2.1 do port", crate::RECUSA).into()),
    }
    // O fallback GLX só roda com GL de hardware: no swrast do Mesa o pixmap entra na
    // textura sem alfa (alpha_size=0 medido), e a transparência sairia errada.
    if crate::renderizador_de_software(&renderer) {
        return Err(format!(
            "{}renderização por software ({renderer}) no caminho GLX: o alfa se perde na textura",
            crate::RECUSA
        )
        .into());
    }

    // Pixmap de conteúdo -> GLXPixmap -> textura (sem cópia pela CPU).
    let pix_attribs = [
        GLX_TEXTURE_TARGET_EXT, GLX_TEXTURE_2D_EXT,
        GLX_TEXTURE_FORMAT_EXT, GLX_TEXTURE_FORMAT_RGBA_EXT,
        0,
    ];
    let glx_pix = unsafe { glXCreatePixmap(xdpy, cfg, src_pixmap as c_ulong, pix_attribs.as_ptr()) };
    if glx_pix == 0 {
        return Err("glXCreatePixmap falhou".into());
    }
    let bind: FnBindTexImage = unsafe { std::mem::transmute(glx_proc("glXBindTexImageEXT")) };
    let release: FnReleaseTexImage = unsafe { std::mem::transmute(glx_proc("glXReleaseTexImageEXT")) };
    let mut tex = 0u32;
    unsafe {
        gl::GenTextures(1, &mut tex);
        gl::BindTexture(gl::TEXTURE_2D, tex);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
        bind(xdpy, glx_pix, GLX_FRONT_LEFT_EXT, std::ptr::null());
    }
    check_gl("glXBindTexImageEXT")?;
    // Diagnóstico: o que o Mesa pôs na textura (alfa, formato interno, texel 0).
    unsafe {
        let (mut ab, mut ia, mut ra) = (0i32, 0i32, 0i32);
        gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_ALPHA_SIZE, &mut ab);
        gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_INTERNAL_FORMAT, &mut ia);
        gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_RED_SIZE, &mut ra);
        println!("diagnóstico textura: alpha_size={ab} red_size={ra} internal=0x{ia:x}");
    }

    let compat = Compat::load()?;
    unsafe {
        gl::Viewport(0, 0, WIN_W as i32, WIN_H as i32);
        (compat.matrix_mode)(GL_PROJECTION);
        (compat.load_identity)();
        (compat.ortho)(0.0, WIN_W as f64, WIN_H as f64, 0.0, -1.0, 1.0);
        (compat.matrix_mode)(GL_MODELVIEW);
        (compat.load_identity)();
        gl::ClearColor(0.0, 0.0, 0.0, 0.0);
        gl::Enable(gl::TEXTURE_2D);
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
    }
    check_gl("estado inicial")?;

    // Quad: v invertido quando o fbconfig diz que a textura é Y-invertida.
    let (v0, v1) = if y_inverted != 0 { (1.0f32, 0.0f32) } else { (0.0, 1.0) };
    let mut ok = true;
    let mut checks_run = 0u32;
    let (w, h) = (WIN_W as i32, WIN_H as i32);
    let (x_left, x_right) = (w / 4, 3 * w / 4);
    let mid_y = h / 2;
    let change_at = frames / 2;
    let check_after_change_at = change_at + 2;
    let recolor = conn.generate_id()?;
    conn.create_gc(recolor, src, &CreateGCAux::new().foreground(SRC_LEFT_LATER))?;

    for frame in 0..frames {
        if frame == change_at {
            conn.poly_fill_rectangle(src, recolor, &[Rectangle { x: 0, y: 0, width: WIN_W / 2, height: WIN_H }])?;
            conn.flush()?;
        }
        // Religa o pixmap a cada quadro: o Mesa copia o conteúdo no bind, e sem isso a
        // mudança da fonte não aparece (é o uso comum de compositores com tfp).
        unsafe {
            gl::Clear(gl::COLOR_BUFFER_BIT);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            bind(xdpy, glx_pix, GLX_FRONT_LEFT_EXT, std::ptr::null());
            (compat.begin)(gl::QUADS);
            (compat.tex_coord)(0.0, v0); (compat.vertex)(0.0, 0.0);
            (compat.tex_coord)(1.0, v0); (compat.vertex)(w as f32, 0.0);
            (compat.tex_coord)(1.0, v1); (compat.vertex)(w as f32, h as f32);
            (compat.tex_coord)(0.0, v1); (compat.vertex)(0.0, h as f32);
            (compat.end)();
        }
        check_gl("desenho do quad")?;

        let mut check = |label: &str, x: i32, want: [u8; 4]| -> Res<()> {
            let got = read_pixel(x, mid_y, h)?;
            let pass = got.iter().zip(want.iter()).all(|(g, e)| (*g as i32 - *e as i32).abs() <= 3);
            println!(
                "checagem [{label}] obtido={got:02x?} esperado={want:02x?} -> {}",
                if pass { "OK" } else { "FALHOU" }
            );
            ok &= pass;
            checks_run += 1;
            Ok(())
        };
        if frame == 0 {
            check("metade esquerda: semi-transparente", x_left, [0x80, 0x40, 0x20, 0x80])?;
            check("metade direita: opaca", x_right, [0x00, 0x00, 0xFF, 0xFF])?;
        }
        if frame == check_after_change_at {
            check("conteúdo vivo: esquerda virou verde opaco", x_left, [0x00, 0xFF, 0x00, 0xFF])?;
        }

        unsafe {
            release(xdpy, glx_pix, GLX_FRONT_LEFT_EXT);
            glXSwapBuffers(xdpy, glx_win);
        }
        thread::sleep(Duration::from_millis(8));
        while let Ok(Some(_)) = conn.poll_for_event() {}
    }

    println!("checagens executadas: {checks_run}");
    if checks_run < 3 {
        ok = false;
        println!("poucas checagens executadas");
    }

    unsafe {
        release(xdpy, glx_pix, GLX_FRONT_LEFT_EXT);
        gl::DeleteTextures(1, &tex);
    }
    conn.free_gc(recolor)?;
    conn.composite_unredirect_window(src, redirect)?;
    conn.free_pixmap(src_pixmap)?;
    conn.flush()?;
    println!("limpeza feita");
    Ok(ok)
}

fn fill_halves<C: Connection>(conn: &C, win: u32, gc: u32, left: u32, right: u32) -> Res<()> {
    conn.change_gc(gc, &x11rb::protocol::xproto::ChangeGCAux::new().foreground(left))?;
    conn.poly_fill_rectangle(win, gc, &[Rectangle { x: 0, y: 0, width: WIN_W / 2, height: WIN_H }])?;
    conn.change_gc(gc, &x11rb::protocol::xproto::ChangeGCAux::new().foreground(right))?;
    conn.poly_fill_rectangle(win, gc, &[Rectangle { x: (WIN_W / 2) as i16, y: 0, width: WIN_W / 2, height: WIN_H }])?;
    conn.flush()?;
    Ok(())
}

fn gl_string(name: u32) -> String {
    unsafe {
        let p = gl::GetString(name);
        if p.is_null() {
            return "(null)".into();
        }
        CStr::from_ptr(p as *const c_char).to_string_lossy().into_owned()
    }
}

/// "2.1 Mesa 26.2.7" → (2, 1).
fn gl_version(s: &str) -> Option<(u32, u32)> {
    let mut parts = s.split_whitespace().next()?.split('.');
    let ma = parts.next()?.parse().ok()?;
    let mi = parts.next()?.parse().ok()?;
    Some((ma, mi))
}

fn check_gl(what: &str) -> Res<()> {
    let e = unsafe { gl::GetError() };
    if e != gl::NO_ERROR {
        return Err(format!("erro GL em {what}: 0x{e:04x}").into());
    }
    Ok(())
}

fn read_pixel(x: i32, y: i32, h: i32) -> Res<[u8; 4]> {
    let mut buf = [0u8; 4];
    unsafe {
        gl::ReadPixels(x, h - 1 - y, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, buf.as_mut_ptr() as *mut c_void);
    }
    check_gl("glReadPixels")?;
    Ok(buf)
}
