// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    screen_time_tracker_lib::run()
}

#[cfg(test)]
mod tests {
    use screen_time_tracker_lib::{classify_auto_category, normalize_app_name, scrub_paths};

    #[test]
    fn test_scrub_paths_windows_and_linux() {
        let input = r"Error at C:\Users\alice\Documents\secret.txt and /home/alice/project/log.txt";
        let output = scrub_paths(input);
        assert!(!output.contains("alice"), "Output still contained username: {}", output);
        assert!(output.contains("[REDACTED_PATH]"));
    }

    #[test]
    fn test_normalize_app_name_browser_sites() {
        assert_eq!(
            normalize_app_name("chrome.exe", "Rust Programming Tutorial - YouTube"),
            "Google Chrome (YouTube Productive)"
        );
        assert_eq!(
            normalize_app_name("msedge.exe", "Funny Gameplay Shorts - YouTube"),
            "Microsoft Edge (YouTube Distracting)"
        );
        assert_eq!(
            normalize_app_name("brave.exe", "Random Video - YouTube"),
            "Brave Browser (YouTube)"
        );
        assert_eq!(
            normalize_app_name("firefox.exe", "osklc/kairos - GitHub"),
            "Firefox (GitHub)"
        );
        assert_eq!(
            normalize_app_name("chrome.exe", "rust lifetimes - StackOverflow"),
            "Google Chrome (StackOverflow)"
        );
    }

    #[test]
    fn test_classify_auto_category_priority() {
        assert_eq!(classify_auto_category("Google Chrome (YouTube Productive)"), "productive");
        assert_eq!(classify_auto_category("Google Chrome (GitHub)"), "productive");
        assert_eq!(classify_auto_category("Google Chrome (StackOverflow)"), "productive");
        assert_eq!(classify_auto_category("Google Chrome (YouTube Distracting)"), "distracting");
        assert_eq!(classify_auto_category("Google Chrome (YouTube)"), "neutral");
        assert_eq!(classify_auto_category("Netflix"), "distracting");
        assert_eq!(classify_auto_category("SomeRandomApp"), "uncategorized");
    }
}
