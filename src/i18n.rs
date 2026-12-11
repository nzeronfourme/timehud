//! Interface languages. One table, exhaustive by construction.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Ru,
    De,
    Es,
    Fr,
    It,
    Pt,
    Pl,
    Uk,
    Tr,
    Zh,
    Ja,
}

impl Language {
    pub const ALL: [Language; 12] = [
        Language::En,
        Language::Ru,
        Language::De,
        Language::Es,
        Language::Fr,
        Language::It,
        Language::Pt,
        Language::Pl,
        Language::Uk,
        Language::Tr,
        Language::Zh,
        Language::Ja,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Ru => "Русский",
            Language::De => "Deutsch",
            Language::Es => "Español",
            Language::Fr => "Français",
            Language::It => "Italiano",
            Language::Pt => "Português",
            Language::Pl => "Polski",
            Language::Uk => "Українська",
            Language::Tr => "Türkçe",
            Language::Zh => "中文",
            Language::Ja => "日本語",
        }
    }

    #[cfg(windows)]
    pub fn detect() -> Self {
        let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        match (id & 0x3ff) as u8 {
            0x19 => Language::Ru,
            0x07 => Language::De,
            0x0a => Language::Es,
            0x0c => Language::Fr,
            0x10 => Language::It,
            0x16 => Language::Pt,
            0x15 => Language::Pl,
            0x22 => Language::Uk,
            0x1f => Language::Tr,
            0x04 => Language::Zh,
            0x11 => Language::Ja,
            _ => Language::En,
        }
    }

    #[cfg(not(windows))]
    pub fn detect() -> Self {
        Language::En
    }
}

macro_rules! strings {
    ($($key:ident : $en:expr, $ru:expr, $de:expr, $es:expr, $fr:expr, $it:expr, $pt:expr, $pl:expr, $uk:expr, $tr:expr, $zh:expr, $ja:expr;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Key {
            $($key),*
        }

        pub fn tr(lang: Language, key: Key) -> &'static str {
            match key {
                $(Key::$key => match lang {
                    Language::En => $en,
                    Language::Ru => $ru,
                    Language::De => $de,
                    Language::Es => $es,
                    Language::Fr => $fr,
                    Language::It => $it,
                    Language::Pt => $pt,
                    Language::Pl => $pl,
                    Language::Uk => $uk,
                    Language::Tr => $tr,
                    Language::Zh => $zh,
                    Language::Ja => $ja,
                }),*
            }
        }
    };
}

strings! {
    Settings: "Settings", "Настройки", "Einstellungen", "Ajustes", "Paramètres", "Impostazioni", "Configurações", "Ustawienia", "Налаштування", "Ayarlar", "设置", "設定";
    Close: "Close", "Закрыть", "Schließen", "Cerrar", "Fermer", "Chiudi", "Fechar", "Zamknij", "Закрити", "Kapat", "关闭", "閉じる";
    Clock: "Clock", "Часы", "Uhr", "Reloj", "Horloge", "Orologio", "Relógio", "Zegar", "Годинник", "Saat", "时钟", "時計";
    Appearance: "Appearance", "Внешний вид", "Aussehen", "Aspecto", "Apparence", "Aspetto", "Aparência", "Wygląd", "Вигляд", "Görünüm", "外观", "外観";
    Window: "Window", "Окно", "Fenster", "Ventana", "Fenêtre", "Finestra", "Janela", "Okno", "Вікно", "Pencere", "窗口", "ウィンドウ";
    Chime: "Sound notification", "Звуковое уведомление", "Tonbenachrichtigung", "Aviso sonoro", "Notification sonore", "Notifica sonora", "Notificação sonora", "Powiadomienie dźwiękowe", "Звукове сповіщення", "Ses bildirimi", "声音通知", "サウンド通知";
    Language: "Language", "Язык", "Sprache", "Idioma", "Langue", "Lingua", "Idioma", "Język", "Мова", "Dil", "语言", "言語";
    Support: "Support", "Поддержка", "Unterstützen", "Apoyar", "Soutenir", "Supporta", "Apoiar", "Wesprzyj", "Підтримка", "Destekle", "支持", "サポート";

    TimeFormat: "Time format", "Формат времени", "Zeitformat", "Formato de hora", "Format de l'heure", "Formato ora", "Formato da hora", "Format czasu", "Формат часу", "Saat biçimi", "时间格式", "時刻の形式";
    ClockTimeZone: "Time zone", "Часовой пояс", "Zeitzone", "Zona horaria", "Fuseau horaire", "Fuso orario", "Fuso horário", "Strefa czasowa", "Часовий пояс", "Saat dilimi", "时区", "タイムゾーン";
    SystemLocal: "System local", "Системное время", "Systemzeit", "Hora del sistema", "Heure du système", "Ora di sistema", "Hora do sistema", "Czas systemowy", "Системний час", "Sistem saati", "系统本地时间", "システム時刻";
    Font: "Font", "Шрифт", "Schrift", "Fuente", "Police", "Carattere", "Fonte", "Czcionka", "Шрифт", "Yazı tipi", "字体", "フォント";
    TextColor: "Text", "Текст", "Text", "Texto", "Texte", "Testo", "Texto", "Tekst", "Текст", "Metin", "文字", "文字";
    AccentColor: "Accent", "Акцент", "Akzent", "Acento", "Accent", "Accento", "Destaque", "Akcent", "Акцент", "Vurgu", "强调色", "アクセント";
    MutedColor: "Muted", "Вторичный", "Gedämpft", "Secundario", "Atténué", "Attenuato", "Atenuado", "Wyciszony", "Другорядний", "Soluk", "次要", "補助";
    Opacity: "Opacity", "Непрозрачность", "Deckkraft", "Opacidad", "Opacité", "Opacità", "Opacidade", "Krycie", "Непрозорість", "Opaklık", "不透明度", "不透明度";

    AlwaysOnTop: "Always on top", "Поверх всех окон", "Immer im Vordergrund", "Siempre visible", "Toujours au premier plan", "Sempre in primo piano", "Sempre no topo", "Zawsze na wierzchu", "Поверх усіх вікон", "Her zaman üstte", "总在最前", "常に最前面";
    StartWithWindows: "Start with Windows", "Запускать вместе с Windows", "Mit Windows starten", "Iniciar con Windows", "Démarrer avec Windows", "Avvia con Windows", "Iniciar com o Windows", "Uruchamiaj z systemem Windows", "Запускати разом із Windows", "Windows ile başlat", "随 Windows 启动", "Windows と共に起動";

    AddTimer: "Add timer", "Добавить таймер", "Timer hinzufügen", "Añadir temporizador", "Ajouter un minuteur", "Aggiungi timer", "Adicionar temporizador", "Dodaj minutnik", "Додати таймер", "Zamanlayıcı ekle", "添加计时器", "タイマーを追加";

    Enabled: "Enabled", "Включено", "Aktiviert", "Activado", "Activé", "Attivo", "Ativado", "Włączone", "Увімкнено", "Etkin", "启用", "有効";
    When: "When", "Когда", "Wann", "Cuándo", "Quand", "Quando", "Quando", "Kiedy", "Коли", "Ne zaman", "何时", "タイミング";
    Volume: "Volume", "Громкость", "Lautstärke", "Volumen", "Volume", "Volume", "Volume", "Głośność", "Гучність", "Ses düzeyi", "音量", "音量";
    Preview: "Preview", "Прослушать", "Anhören", "Escuchar", "Écouter", "Ascolta", "Ouvir", "Posłuchaj", "Прослухати", "Dinle", "试听", "試聴";
    EveryHour: "Every hour", "Каждый час", "Jede Stunde", "Cada hora", "Chaque heure", "Ogni ora", "A cada hora", "Co godzinę", "Щогодини", "Her saat", "每小时", "毎時";
    EveryHalf: "Every half hour", "Каждые полчаса", "Jede halbe Stunde", "Cada media hora", "Toutes les demi-heures", "Ogni mezz'ora", "A cada meia hora", "Co pół godziny", "Щопівгодини", "Her yarım saatte", "每半小时", "30分ごと";
    EveryQuarter: "Every quarter hour", "Каждые 15 минут", "Jede Viertelstunde", "Cada cuarto de hora", "Chaque quart d'heure", "Ogni quarto d'ora", "A cada quinze minutos", "Co kwadrans", "Щочверть години", "Her çeyrek saatte", "每十五分钟", "15分ごと";

    Tools: "Tools", "Инструменты", "Werkzeuge", "Herramientas", "Outils", "Strumenti", "Ferramentas", "Narzędzia", "Інструменти", "Araçlar", "工具", "ツール";
    Stopwatch: "Stopwatch", "Секундомер", "Stoppuhr", "Cronómetro", "Chronomètre", "Cronometro", "Cronômetro", "Stoper", "Секундомір", "Kronometre", "秒表", "ストップウォッチ";
    Countdown: "Countdown", "Таймер", "Countdown", "Cuenta atrás", "Minuteur", "Conto alla rovescia", "Contagem regressiva", "Odliczanie", "Таймер", "Geri sayım", "倒计时", "カウントダウン";
    Start: "Start", "Старт", "Start", "Iniciar", "Démarrer", "Avvia", "Iniciar", "Start", "Старт", "Başlat", "开始", "開始";
    Pause: "Pause", "Пауза", "Pause", "Pausa", "Pause", "Pausa", "Pausar", "Pauza", "Пауза", "Duraklat", "暂停", "一時停止";
    Reset: "Reset", "Сброс", "Zurücksetzen", "Reiniciar", "Réinitialiser", "Reimposta", "Redefinir", "Resetuj", "Скинути", "Sıfırla", "重置", "リセット";
    Duration: "Duration", "Длительность", "Dauer", "Duración", "Durée", "Durata", "Duração", "Czas trwania", "Тривалість", "Süre", "时长", "時間";

    ShowHide: "Show / hide", "Показать / скрыть", "Zeigen / verbergen", "Mostrar / ocultar", "Afficher / masquer", "Mostra / nascondi", "Mostrar / ocultar", "Pokaż / ukryj", "Показати / сховати", "Göster / gizle", "显示 / 隐藏", "表示 / 非表示";

    SupportStar: "Star on GitHub", "Звезда на GitHub", "Stern auf GitHub", "Estrella en GitHub", "Étoile sur GitHub", "Stella su GitHub", "Estrela no GitHub", "Gwiazdka na GitHubie", "Зірка на GitHub", "GitHub'da yıldızla", "在 GitHub 上加星", "GitHub でスター";
    SupportDonateX: "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX", "DonateX";
    SupportBoosty: "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty", "Boosty";
    SupportTelegram: "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram";
}

#[cfg(test)]
impl Key {
    pub const ALL: &'static [Key] = &[
        Key::Settings,
        Key::Close,
        Key::Clock,
        Key::Appearance,
        Key::Window,
        Key::Chime,
        Key::Language,
        Key::Support,
        Key::TimeFormat,
        Key::ClockTimeZone,
        Key::SystemLocal,
        Key::Font,
        Key::TextColor,
        Key::AccentColor,
        Key::MutedColor,
        Key::Opacity,
        Key::AlwaysOnTop,
        Key::StartWithWindows,
        Key::AddTimer,
        Key::Enabled,
        Key::When,
        Key::Volume,
        Key::Preview,
        Key::EveryHour,
        Key::EveryHalf,
        Key::EveryQuarter,
        Key::Tools,
        Key::Stopwatch,
        Key::Countdown,
        Key::Start,
        Key::Pause,
        Key::Reset,
        Key::Duration,
        Key::ShowHide,
        Key::SupportStar,
        Key::SupportDonateX,
        Key::SupportBoosty,
        Key::SupportTelegram,
    ];
}

pub fn t(lang: Language, key: Key) -> &'static str {
    tr(lang, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_text_for_every_key() {
        for key in Key::ALL {
            for lang in Language::ALL {
                assert!(!tr(lang, *key).is_empty(), "{lang:?} {key:?}");
            }
        }
    }

    #[test]
    fn twelve_languages_are_registered() {
        assert_eq!(Language::ALL.len(), 12);
    }

    #[test]
    fn languages_differ() {
        assert_ne!(
            tr(Language::En, Key::Settings),
            tr(Language::Ru, Key::Settings)
        );
    }

    #[test]
    fn new_languages_are_not_english_copies() {
        // Product names and genuinely identical short typographic labels.
        let exceptions = [
            Key::SupportDonateX,
            Key::SupportBoosty,
            Key::SupportTelegram,
            Key::Start,
            Key::Pause,
            Key::AccentColor,
            Key::Volume,
        ];
        let new_languages = [
            Language::Fr,
            Language::It,
            Language::Pt,
            Language::Pl,
            Language::Uk,
            Language::Tr,
            Language::Zh,
            Language::Ja,
        ];
        for lang in new_languages {
            for key in Key::ALL {
                if exceptions.contains(key) {
                    continue;
                }
                assert_ne!(
                    tr(lang, *key),
                    tr(Language::En, *key),
                    "{lang:?} {key:?} is an English copy"
                );
            }
        }
    }
}
