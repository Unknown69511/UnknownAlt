/// Roblox's numeric reason is at the end of the log entry, sometimes before a symbolic suffix.
pub fn code(reason: &str) -> Option<u32> {
    let reason = reason.trim();
    let head = reason.rsplit_once(" (").filter(|(_, suffix)| suffix.ends_with(')')).map_or(reason, |(head, _)| head);
    head.split_ascii_whitespace().last()?.parse().ok()
}

pub fn stop(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    matches!(code(reason), Some(264 | 268 | 273 | 278 | 285 | 524 | 600))
        || lower.contains("banned") || lower.contains("not authorized") || lower.contains("age restriction")
}

pub fn connection_lost(reason: &str) -> bool {
    matches!(code(reason), Some(266 | 277 | 279)) && !stop(reason)
}

pub fn teleport_failed(reason: &str) -> bool {
    matches!(code(reason), Some(769..=773)) && !stop(reason)
}

pub fn use_other_server(reason: &str) -> bool {
    matches!(code(reason), Some(271 | 274 | 275 | 288 | 610 | 769..=773))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_manual_exits_and_refusals() {
        assert!(stop("Disconnected with reason: 600"));
        assert!(stop("Connection closed by server for reason: 264 (AlreadyPlaying)"));
        assert!(stop("Client was banned from this experience"));
        assert!(use_other_server("Connection closed with reason: 288 (ServerShutdown)"));
        assert!(use_other_server("Teleport failed with reason: 772"));
        assert!(!use_other_server("Disconnected with reason: 277"));
        assert!(!stop("Disconnected with reason: 277"));
    }
}
