//! PoC do port X11 do mide: composição por hardware com XComposite + EGL.
//!
//! Pipeline demonstrada:
//! 1. uma janela-fonte com visual ARGB (32 bits) é desenhada pelo X (semi-transparente);
//! 2. a fonte é redirecionada (`XCompositeRedirectWindow`, modo Manual) e o pixmap do
//!    conteúdo é obtido com `XCompositeNameWindowPixmap` (sem `XGetImage`);
//! 3. uma janela-destino ARGB recebe um contexto EGL OpenGL 2.1 (compatibilidade, sem
//!    VAO/FBO/shaders: pipeline fixa);
//! 4. o pixmap vira textura por `eglCreateImageKHR(EGL_NATIVE_PIXMAP_KHR)` +
//!    `glEGLImageTargetTexture2DOES`, desenhada num quad com blend pré-multiplicado;
//! 5. a PoC lê de volta os pixels do framebuffer e confere a transparência real.
//!
//! Uso: `poc_xcomposite [--frames N]` (padrão 240). Sai com 0 se todas as checagens passarem.

use std::ffi::{c_char, c_void, CStr, CString};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::render::ConnectionExt as _;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{
    ColormapAlloc, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, Rectangle, Visualtype,
    WindowClass,
};
use x11rb::xcb_ffi::XCBConnection;

mod glx_tfp;

// ---------------------------------------------------------------- EGL (FFI mínimo)

type EglDisplay = *mut c_void;
type EglConfig = *mut c_void;
type EglContext = *mut c_void;
type EglSurface = *mut c_void;
type EglImage = *mut c_void;
type EglInt = i32;
type EglBoolean = u32;
type EglEnum = u32;

const EGL_FALSE: EglBoolean = 0;
const EGL_NONE: EglInt = 0x3038;
const EGL_OPENGL_API: EglEnum = 0x30A2;
const EGL_WINDOW_BIT: EglInt = 0x0004;
const EGL_OPENGL_BIT: EglInt = 0x0008;
const EGL_SURFACE_TYPE: EglInt = 0x3033;
const EGL_RENDERABLE_TYPE: EglInt = 0x3040;
const EGL_RED_SIZE: EglInt = 0x3024;
const EGL_GREEN_SIZE: EglInt = 0x3023;
const EGL_BLUE_SIZE: EglInt = 0x3022;
const EGL_ALPHA_SIZE: EglInt = 0x3021;
const EGL_NATIVE_VISUAL_ID: EglInt = 0x302E;
const EGL_PLATFORM_XCB_EXT: EglEnum = 0x31DC;
const EGL_PLATFORM_X11_EXT: EglEnum = 0x31D5;
const EGL_NATIVE_PIXMAP_KHR: EglEnum = 0x30B0;
const EGL_CONFIG_MAX: usize = 256;

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
}

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    fn eglBindAPI(api: EglEnum) -> EglBoolean;
    fn eglInitialize(dpy: EglDisplay, major: *mut EglInt, minor: *mut EglInt) -> EglBoolean;
    fn eglChooseConfig(
        dpy: EglDisplay,
        attribs: *const EglInt,
        configs: *mut EglConfig,
        max: EglInt,
        num: *mut EglInt,
    ) -> EglBoolean;
    fn eglGetConfigAttrib(
        dpy: EglDisplay,
        cfg: EglConfig,
        attrib: EglInt,
        value: *mut EglInt,
    ) -> EglBoolean;
    fn eglCreateContext(
        dpy: EglDisplay,
        cfg: EglConfig,
        share: EglContext,
        attribs: *const EglInt,
    ) -> EglContext;
    fn eglMakeCurrent(
        dpy: EglDisplay,
        draw: EglSurface,
        read: EglSurface,
        ctx: EglContext,
    ) -> EglBoolean;
    fn eglSwapBuffers(dpy: EglDisplay, surface: EglSurface) -> EglBoolean;
    fn eglSwapInterval(dpy: EglDisplay, interval: EglInt) -> EglBoolean;
    fn eglGetError() -> EglInt;
}

type FnGetPlatformDisplayExt =
    unsafe extern "C" fn(EglEnum, *mut c_void, *const EglInt) -> EglDisplay;
type FnCreatePlatformWindowSurfaceExt =
    unsafe extern "C" fn(EglDisplay, EglConfig, *mut c_void, *const EglInt) -> EglSurface;
type FnCreateImageKhr =
    unsafe extern "C" fn(EglDisplay, EglContext, EglEnum, *mut c_void, *const EglInt) -> EglImage;
type FnImageTargetTexture = unsafe extern "C" fn(u32, *mut c_void);

/// Carrega um ponteiro de função pelo `eglGetProcAddress` (extensões e funções GL).
fn proc_addr(name: &str) -> *const c_void {
    let c = CString::new(name).expect("nome sem NUL");
    unsafe { eglGetProcAddress(c.as_ptr()) }
}


// ---------------------------------------------------------------- GL 2.1 de compatibilidade
//
// O crate `gl` gera só o núcleo moderno; a pipeline fixa do GL 2.1 (glBegin, glOrtho...)
// é carregada à mão pelo eglGetProcAddress. Ela existe só no perfil de compatibilidade,
// que é o que um contexto EGL OpenGL sem versão pedida entrega.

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

impl Compat {
    fn load() -> Res<Compat> {
        fn get<T>(name: &str) -> Res<T> {
            let p = proc_addr(name);
            if p.is_null() {
                return Err(format!("função GL {name} ausente (sem perfil de compatibilidade?)").into());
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

// ---------------------------------------------------------------- Helpers de erro

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn egl_err(what: &str) -> Box<dyn std::error::Error> {
    format!("{what} (eglGetError=0x{:04x})", unsafe { eglGetError() }).into()
}

// ---------------------------------------------------------------- Main

fn main() -> ExitCode {
    match run() {
        Ok(true) => {
            println!("RESULTADO: PASS");
            ExitCode::SUCCESS
        }
        Ok(false) => {
            println!("RESULTADO: FAIL (ver as checagens acima)");
            ExitCode::FAILURE
        }
        Err(e) => {
            let msg = e.to_string();
            if let Some(motivo) = msg.strip_prefix(RECUSA) {
                println!("RECUSADO: {motivo}");
                println!("o mide não usa cópia pela CPU como fallback: sem GL de hardware, o caminho X11 composto fica desligado");
                ExitCode::from(2)
            } else {
                eprintln!("erro: {msg}");
                ExitCode::FAILURE
            }
        }
    }
}

/// Prefixo de erro para "esta máquina não pode usar o caminho" (não é bug).
pub(crate) const RECUSA: &str = "recusa: ";

/// Renderização por software (Mesa llvmpipe/softpipe, swrast): não importa pixmap de X.
pub(crate) fn renderizador_de_software(renderer: &str) -> bool {
    let r = renderer.to_ascii_lowercase();
    ["llvmpipe", "softpipe", "swrast", "software"].iter().any(|m| r.contains(m))
}

fn frames_arg() -> u32 {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--frames" {
            if let Some(n) = args.next().and_then(|v| v.parse().ok()) {
                return n;
            }
        }
    }
    240
}

/// Premultiplicado (como o Composite entrega): A=0x80 e cor 0x80,0x40,0x20.
const SRC_LEFT: u32 = 0x8080_4020;
/// Opaco azul, metade direita da fonte.
const SRC_RIGHT: u32 = 0xFF00_00FF;
/// Depois de alguns quadros, a metade esquerda vira verde opaco (prova de conteúdo vivo).
const SRC_LEFT_LATER: u32 = 0xFF00_FF00;

const WIN_W: u16 = 320;
const WIN_H: u16 = 240;

fn run() -> Res<bool> {
    let frames = frames_arg();

    // --- X: conexão em XCB (o EGL precisa do xcb_connection_t*) ---
    let (conn, screen_num) = XCBConnection::connect(None)?;
    let screen = conn.setup().roots[screen_num].clone();
    println!("X: tela {screen_num}, raiz 0x{:x}", screen.root);

    // Extensões: versões mínimas.
    let comp = conn.composite_query_version(0, 4)?.reply()?;
    println!("Composite {}.{}", comp.major_version, comp.minor_version);
    let xfx = conn.xfixes_query_version(5, 0)?.reply()?;
    println!("XFixes {}.{}", xfx.major_version, xfx.minor_version);
    let rnd = conn.render_query_version(0, 11)?.reply()?;
    println!("Render {}.{}", rnd.major_version, rnd.minor_version);

    // Decisão de caminho: com DRI3 segue o EGL (principal); sem DRI3 (ou com `--glx`)
    // usa GLX_EXT_texture_from_pixmap (fallback, opção b do checkpoint 1).
    let dri3 = conn.query_extension(b"DRI3")?.reply()?.present;
    let forcar_glx = std::env::args().any(|a| a == "--glx");
    if forcar_glx || !dri3 {
        println!(
            "caminho: GLX_EXT_texture_from_pixmap ({})",
            if forcar_glx { "forçado com --glx" } else { "DRI3 ausente" }
        );
        drop(conn);
        return glx_tfp::run(frames);
    }
    println!("caminho: EGL (DRI3 presente)");

    // Primeiro o platform XCB (Mesa). Drivers proprietários como o da NVIDIA só aceitam
    // o platform Xlib: nesse caso abrimos um Display* no mesmo servidor (os XIDs são
    // globais, então as janelas e o pixmap criados por x11rb valem para o EGL).
    let raw = conn.get_raw_xcb_connection();
    let get_display: FnGetPlatformDisplayExt = unsafe {
        std::mem::transmute(proc_addr("eglGetPlatformDisplayEXT"))
    };
    let mut use_xlib = false;
    let mut dpy = unsafe { get_display(EGL_PLATFORM_XCB_EXT, raw, std::ptr::null()) };
    if dpy.is_null() || unsafe { eglInitialize(dpy, &mut 0, &mut 0) } == EGL_FALSE {
        let xdpy = unsafe { XOpenDisplay(std::ptr::null()) };
        if xdpy.is_null() {
            return Err("XOpenDisplay falhou (EGL via Xlib)".into());
        }
        dpy = unsafe { get_display(EGL_PLATFORM_X11_EXT, xdpy, std::ptr::null()) };
        use_xlib = true;
        if dpy.is_null() {
            return Err(egl_err("eglGetPlatformDisplayEXT falhou (xcb e x11)"));
        }
    }
    println!("EGL: platform {}", if use_xlib { "X11 (Xlib)" } else { "XCB" });
    let (mut major, mut minor) = (0, 0);
    if unsafe { eglInitialize(dpy, &mut major, &mut minor) } == EGL_FALSE {
        return Err(egl_err("eglInitialize falhou"));
    }
    println!("EGL {major}.{minor}");
    if unsafe { eglBindAPI(EGL_OPENGL_API) } == EGL_FALSE {
        return Err(egl_err("eglBindAPI(OpenGL) falhou"));
    }

    let cfg_attribs = [
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_BIT,
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8,
        EGL_NONE,
    ];
    let mut configs = [std::ptr::null_mut(); EGL_CONFIG_MAX];
    let mut n: EglInt = 0;
    unsafe {
        eglChooseConfig(dpy, cfg_attribs.as_ptr(), configs.as_mut_ptr(), EGL_CONFIG_MAX as i32, &mut n);
    }
    // A janela precisa do visual do config (EGL_NATIVE_VISUAL_ID).
    // O visual da janela sai dos configs que o driver anuncia (a NVIDIA não usa o visual
    // ARGB "padrão" da tela): o primeiro config com alpha que casa com um visual de 32 bits.
    let depth32: Vec<Visualtype> = screen
        .allowed_depths
        .iter()
        .filter(|d| d.depth == 32)
        .flat_map(|d| d.visuals.iter())
        .cloned()
        .collect();
    let mut chosen = None;
    for &c in &configs[..n.max(0) as usize] {
        let mut vid: EglInt = 0;
        unsafe { eglGetConfigAttrib(dpy, c, EGL_NATIVE_VISUAL_ID, &mut vid) };
        if let Some(v) = depth32.iter().find(|v| v.visual_id as i32 == vid) {
            chosen = Some((c, v.clone()));
            break;
        }
    }
    let (cfg, argb) = chosen.ok_or("nenhum config EGL com visual ARGB de 32 bits")?;
    println!("visual ARGB: id 0x{:x} (config EGL escolhido)", argb.visual_id);

    let colormap = conn.generate_id()?;
    conn.create_colormap(ColormapAlloc::NONE, colormap, screen.root, argb.visual_id)?;

    // --- Janela-fonte (semi-transparente), redirecionada ---
    let src = conn.generate_id()?;
    conn.create_window(
        32,
        src,
        screen.root,
        40,
        40,
        WIN_W,
        WIN_H,
        0,
        WindowClass::INPUT_OUTPUT,
        argb.visual_id,
        &CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(colormap)
            .event_mask(EventMask::EXPOSURE),
    )?;
    conn.map_window(src)?;

    // Manual é o modo de um compositor (o mide). Se outro compositor já segura a redireção
    // Manual (ex.: xfwm4 na sessão de teste), o servidor responde BadAccess e a PoC usa
    // Automatic só para validar o resto do caminho (NameWindowPixmap + EGL).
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
    // Round-trip: a Composite só responde depois de criar o pixmap. Sem isso, o EGL (que
    // usa outra conexão, Xlib) podia usar o XID antes do servidor processá-lo (BadPixmap)
    // e erros assíncronos do NameWindowPixmap ficariam escondidos.
    let pm = conn.get_geometry(src_pixmap)?.reply()?;
    println!("pixmap de conteúdo {}x{} depth {}", pm.width, pm.height, pm.depth);
    // Desenho depois da redireção: o conteúdo de antes dela fica indefinido no backing.
    let gc = conn.generate_id()?;
    conn.create_gc(gc, src, &CreateGCAux::new().foreground(SRC_LEFT))?;
    fill_halves(&conn, src, gc, SRC_LEFT, SRC_RIGHT)?;

    println!("fonte 0x{src:x} redirecionada, pixmap de conteúdo 0x{src_pixmap:x}");

    // --- Janela-destino ARGB ---
    let dst = conn.generate_id()?;
    conn.create_window(
        32,
        dst,
        screen.root,
        400,
        40,
        WIN_W,
        WIN_H,
        0,
        WindowClass::INPUT_OUTPUT,
        argb.visual_id,
        &CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(colormap),
    )?;
    conn.map_window(dst)?;
    conn.flush()?;

    // --- EGL: display XCB, config com o mesmo visual, contexto OpenGL 2.1 ---
    // OpenGL 2.1: sem atributos de versão → perfil de compatibilidade 1.x/2.x.
    // Em Mesa, MESA_GL_VERSION_OVERRIDE=2.1 limita o que o driver anuncia.
    let ctx = unsafe { eglCreateContext(dpy, cfg, std::ptr::null_mut(), std::ptr::null()) };
    if ctx.is_null() {
        return Err(egl_err("eglCreateContext falhou"));
    }
    let create_surface: FnCreatePlatformWindowSurfaceExt = unsafe {
        std::mem::transmute(proc_addr("eglCreatePlatformWindowSurfaceEXT"))
    };
    // XCB: ponteiro para xcb_window_t (u32). Xlib: ponteiro para Window (unsigned long).
    let mut dst_native32 = dst;
    let mut dst_native64 = dst as u64;
    let native_ptr: *mut c_void = if use_xlib {
        &mut dst_native64 as *mut u64 as *mut c_void
    } else {
        &mut dst_native32 as *mut u32 as *mut c_void
    };
    let surf = unsafe { create_surface(dpy, cfg, native_ptr, std::ptr::null()) };
    if surf.is_null() {
        return Err(egl_err("eglCreatePlatformWindowSurfaceEXT falhou"));
    }
    if unsafe { eglMakeCurrent(dpy, surf, surf, ctx) } == EGL_FALSE {
        return Err(egl_err("eglMakeCurrent falhou"));
    }
    unsafe { eglSwapInterval(dpy, 1) };

    // --- GL: versão, extensões necessárias ---
    gl::load_with(|s| proc_addr(s));
    let version = gl_string(gl::VERSION);
    let renderer = gl_string(gl::RENDERER);
    let exts = gl_string(gl::EXTENSIONS);
    println!("GL: {version} | {renderer}");
    let glsl = gl_string(gl::SHADING_LANGUAGE_VERSION);
    println!("GLSL: {glsl} (esta PoC usa pipeline fixa, sem shaders)");
    // Piso do port: OpenGL 2.1 (qualquer hardware com 2.1 ou superior, não só um fornecedor).
    match gl_version(&version) {
        Some((ma, mi)) if (ma, mi) >= (2, 1) => {}
        _ => return Err(format!("{RECUSA}OpenGL {version} abaixo do mínimo 2.1 do port").into()),
    }
    // Política (decisão de 2026-11-17): sem GL de hardware não há caminho composto.
    // Nada de XGetImage/XShmGetImage como fallback.
    if renderizador_de_software(&renderer) {
        return Err(format!(
            "{RECUSA}renderização por software ({renderer}); é preciso um driver Mesa/GL de hardware"
        )
        .into());
    }
    if !exts.split_whitespace().any(|e| e == "GL_OES_EGL_image") {
        return Err(format!("{RECUSA}GL_OES_EGL_image ausente: sem pixmap→textura por EGL").into());
    }
    let create_image: FnCreateImageKhr =
        unsafe { std::mem::transmute(proc_addr("eglCreateImageKHR")) };
    let image_target: FnImageTargetTexture =
        unsafe { std::mem::transmute(proc_addr("glEGLImageTargetTexture2DOES")) };
    if (create_image as usize) == 0 || (image_target as usize) == 0 {
        return Err("eglCreateImageKHR/glEGLImageTargetTexture2DOES indisponíveis".into());
    }

    // Pixmap → EGLImage → textura.
    let image = unsafe {
        create_image(
            dpy,
            std::ptr::null_mut(),
            EGL_NATIVE_PIXMAP_KHR,
            src_pixmap as usize as *mut c_void,
            std::ptr::null(),
        )
    };
    if image.is_null() {
        return Err(format!(
            "{RECUSA}o driver não importa pixmap do X (eglCreateImageKHR: {})",
            egl_err("falhou")
        )
        .into());
    }
    let mut tex = 0u32;
    unsafe {
        gl::GenTextures(1, &mut tex);
        gl::BindTexture(gl::TEXTURE_2D, tex);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
        image_target(gl::TEXTURE_2D, image);
    }
    check_gl("glEGLImageTargetTexture2DOES")?;

    // --- Estado de desenho: pipeline fixa, blend pré-multiplicado ---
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

    // --- Loop de quadros ---
    let mut ok = true;
    let mut checks_run = 0u32;
    let (w, h) = (WIN_W as i32, WIN_H as i32);
    let (x_left, x_right) = (w / 4, 3 * w / 4);
    let mid_y = h / 2;
    // Metade do caminho: a fonte muda sozinha e o destino deve mostrar a mudança.
    let change_at = frames / 2;
    let check_after_change_at = change_at + 2;

    let recolor = conn.generate_id()?;
    conn.create_gc(recolor, src, &CreateGCAux::new().foreground(SRC_LEFT_LATER))?;

    for frame in 0..frames {
        if frame == change_at {
            conn.poly_fill_rectangle(src, recolor, &[Rectangle { x: 0, y: 0, width: WIN_W / 2, height: WIN_H }])?;
            conn.flush()?;
        }

        unsafe {
            gl::Clear(gl::COLOR_BUFFER_BIT);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            (compat.begin)(gl::QUADS);
            (compat.tex_coord)(0.0, 0.0); (compat.vertex)(0.0, 0.0);
            (compat.tex_coord)(1.0, 0.0); (compat.vertex)(w as f32, 0.0);
            (compat.tex_coord)(1.0, 1.0); (compat.vertex)(w as f32, h as f32);
            (compat.tex_coord)(0.0, 1.0); (compat.vertex)(0.0, h as f32);
            (compat.end)();
        }
        check_gl("desenho do quad")?;

        // Checagens lidas do framebuffer antes do swap.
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

        unsafe { eglSwapBuffers(dpy, surf) };
        // Sem vsync real (Xvfb/swrast) a espera é feita aqui, para não girar a CPU.
        thread::sleep(Duration::from_millis(8));
        // Só drenamos eventos para a fila não crescer.
        while let Ok(Some(_)) = conn.poll_for_event() {}
    }

    println!("checagens executadas: {checks_run}");
    if checks_run < 3 {
        ok = false;
        println!("poucas checagens executadas");
    }

    // Limpeza.
    unsafe {
        gl::DeleteTextures(1, &tex);
        eglMakeCurrent(dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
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
    conn.poly_fill_rectangle(
        win,
        gc,
        &[Rectangle { x: (WIN_W / 2) as i16, y: 0, width: WIN_W / 2, height: WIN_H }],
    )?;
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

/// "2.1 Mesa 26.2.7" → (2, 1); "4.6.0 NVIDIA 580" → (4, 6).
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

/// Lê um pixel RGBA do framebuffer (origem da janela no canto de cima à esquerda).
fn read_pixel(x: i32, y: i32, h: i32) -> Res<[u8; 4]> {
    let mut buf = [0u8; 4];
    unsafe {
        gl::ReadPixels(x, h - 1 - y, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, buf.as_mut_ptr() as *mut c_void);
    }
    check_gl("glReadPixels")?;
    Ok(buf)
}
