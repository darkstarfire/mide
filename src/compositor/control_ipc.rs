//! Mensagens tipadas do canal de controle do mide (`$XDG_RUNTIME_DIR/<socket>.ctl`).
//!
//! O transporte continua sendo um socket Unix com uma linha por pedido/resposta (o
//! mesmo de `control.rs`), mas o conteúdo da linha é JSON serializado com `serde`,
//! versionado, em vez de strings de comando parseadas à mão.
//!
//! O servidor (`control.rs`) tenta interpretar cada linha como JSON tipado primeiro;
//! se falhar, cai no parsing legado de strings (comandos `list`, `glass ...`,
//! `window_style ...` etc.). Assim clientes antigos continuam funcionando e clientes
//! novos (`mide-ui`) usam mensagens tipadas.

use serde::{Deserialize, Serialize};

/// Versão do protocolo de mensagens tipadas. Incrementada sempre que o enum mudar.
pub const CONTROL_PROTOCOL_VERSION: u32 = 1;

/// Uma mensagem tipada do cliente para o compositor (ou a resposta dele).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", content = "args", rename_all = "snake_case")]
pub enum ControlMessage {
    /// Consulta a aparência atual do servidor (tema, cor de destaque, escuro).
    /// Resposta: `AppearanceInfo`.
    AppearanceQuery,
    /// Pede o estilo de janela de um app (`window_style` legado tipado).
    WindowStyle {
        /// `app:<app_id>` ou apenas o `app_id` (sem o prefixo `app:`).
        app: String,
        /// Raio dos cantos em pixels (0 a 40).
        radius: i32,
    },
    /// Regiões de vidro de uma camada (`glass` legado tipado).
    GlassRegions {
        /// Nome da camada (ex.: `"mide-dock"`, `"mide-bar#0"`, `"app:mide-files"`).
        namespace: String,
        /// Regiões pedidas; lista vazia limpa as regiões da camada.
        regions: Vec<GlassRegion>,
    },
}

/// Uma região de vidro pedida por uma camada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlassRegion {
    /// Raio dos cantos em pixels.
    pub radius: f32,
    /// Opacidade do vidro (0 a 1); 1 = vidro cheio.
    pub alpha: f32,
    /// Retângulo relativo à camada, em pontos lógicos.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Resposta do servidor a `AppearanceQuery`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceInfo {
    /// `"light"` ou `"dark"`.
    pub theme: String,
    /// Chave da cor de destaque (ex.: `"blue"`).
    pub accent: String,
    /// Se o tema escuro está ativo.
    pub dark: bool,
    /// Se o tingido do vidro está ligado.
    pub tint: bool,
}

/// Uma linha do protocolo tipado: versão + mensagem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlFrame {
    pub version: u32,
    pub message: ControlMessage,
}

/// Resposta tipada do servidor para o cliente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", content = "args", rename_all = "snake_case")]
pub enum ControlReply {
    /// Resposta a `AppearanceQuery`.
    Appearance(AppearanceInfo),
    /// O pedido foi aplicado com sucesso.
    Ok,
    /// Erro ao processar o pedido.
    Error { message: String },
}

/// Tenta interpretar uma linha como um quadro tipado. Retorna `None` se a linha não
/// for JSON tipado (o chamador deve então tentar o parsing legado de strings).
pub fn parse_frame(line: &str) -> Option<ControlFrame> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    // Só é quadro tipado se tiver o campo "version" (número) e "op" ou "message".
    let version = value.get("version")?.as_u64()? as u32;
    if version != CONTROL_PROTOCOL_VERSION {
        return None;
    }
    serde_json::from_value(value).ok()
}

/// Converte uma `GlassRegion` tipada no formato legado de string
/// (`raio[@opacidade]:x,y,w,h`), usado pelo `parse_glass` do `control.rs`.
pub fn glass_region_to_legacy(region: &GlassRegion) -> String {
    if region.alpha >= 0.999 {
        format!("{}:{},{},{},{}", region.radius, region.x, region.y, region.w, region.h)
    } else {
        format!("{:.2}@{}:{},{},{},{}", region.radius, region.alpha, region.x, region.y, region.w, region.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadro_tipado_serializa_e_deserializa() {
        let frame = ControlFrame {
            version: CONTROL_PROTOCOL_VERSION,
            message: ControlMessage::WindowStyle {
                app: "app:mide-files".into(),
                radius: 24,
            },
        };
        let line = serde_json::to_string(&frame).unwrap();
        let de: ControlFrame = serde_json::from_str(&line).unwrap();
        assert_eq!(de.version, frame.version);
        assert_eq!(de.message, frame.message);
        assert!(line.contains("\"op\":\"window_style\""));
        assert!(line.contains("\"version\":1"));
    }

    #[test]
    fn regiao_de_vidro_para_legado() {
        let cheia = GlassRegion { radius: 28.0, alpha: 1.0, x: 0, y: 0, w: 200, h: 120 };
        assert_eq!(glass_region_to_legacy(&cheia), "28:0,0,200,120");
        let fade = GlassRegion { radius: 10.0, alpha: 0.5, x: 4, y: 31, w: 200, h: 120 };
        // {:.2} aplica ao raio (10.00), {} ao alpha (0.5).
        assert_eq!(glass_region_to_legacy(&fade), "10.00@0.5:4,31,200,120");
    }

    #[test]
    fn aparencia_resposta_roundtrip() {
        let info = AppearanceInfo { theme: "dark".into(), accent: "purple".into(), dark: true, tint: true };
        let reply = ControlReply::Appearance(info.clone());
        let frame = ControlFrame { version: CONTROL_PROTOCOL_VERSION, message: ControlMessage::AppearanceQuery };
        let _ = reply;
        let line = serde_json::to_string(&frame).unwrap();
        let de: ControlFrame = serde_json::from_str(&line).unwrap();
        assert_eq!(de.message, ControlMessage::AppearanceQuery);
        let reply_line = serde_json::to_string(&reply).unwrap();
        let de_reply: ControlReply = serde_json::from_str(&reply_line).unwrap();
        assert!(matches!(de_reply, ControlReply::Appearance(a) if a == info));
    }

    #[test]
    fn versao_desconhecida_nao_e_quadro_tipado() {
        let ruim = r#"{"version":99,"op":"appearance_query"}"#;
        assert!(parse_frame(ruim).is_none());
        // Linha legado não é quadro tipado.
        assert!(parse_frame("glass mide-dock 28:0,0,200,120").is_none());
        assert!(parse_frame("list").is_none());
        assert!(parse_frame("").is_none());
    }

    #[test]
    fn versao_ausente_nao_eh_tipado() {
        // Sem o campo "version" não é quadro tipado.
        assert!(parse_frame(r#"{"op":"appearance_query"}"#).is_none());
    }
}
