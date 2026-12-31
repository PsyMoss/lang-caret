//! Interface texts. To add a language: one more `Strings` and one line in `pick`.
use std::sync::OnceLock;

pub struct Strings {
    pub rtl: bool,
    pub decimal: char,
    pub tip: &'static str,
    pub title: &'static str,
    pub settings: &'static str,
    pub pause: &'static str,
    pub autostart: &'static str,
    pub exit: &'static str,
    pub opacity: &'static str,
    pub size: &'static str,
    pub fade: &'static str,
    pub never: &'static str,
    /// `{}` is the number of seconds.
    pub after: &'static str,
    pub games: &'static str,
    pub colors: &'static str,
    pub reset: &'static str,
    pub sample: &'static str,
    pub feedback: &'static str,
    pub update: &'static str,
    pub wait: &'static str,
    pub install: &'static str,
    pub offer: &'static str,
    pub remove: &'static str,
    pub removed: &'static str,
    pub install_failed: &'static str,
    pub latest: &'static str,
    /// `{}` is the new version.
    pub available: &'static str,
    pub failed: &'static str,
}

static EN: Strings = Strings {
    rtl: false, decimal: '.',
    tip: "LangCaret - keyboard language at the caret", title: "LangCaret - settings", settings: "Settings...",
    pause: "Pause", autostart: "Start with Windows", exit: "Exit",
    opacity: "Opacity", size: "Size", fade: "Fade out", never: "never", after: "after {} s without typing",
    games: "Show in games (bottom left corner)", colors: "Colors: click a language to change", reset: "Reset all", sample: "This is how the label looks",
    feedback: "Feedback", update: "Check for updates", wait: "Please wait...", install: "Update now",
    offer: "Install LangCaret on this computer?\n\nYes - install: shortcuts on the desktop and in the Start menu, start with Windows.\nNo - just run it from this folder.",
    remove: "Remove LangCaret and its settings?", removed: "LangCaret has been removed.", install_failed: "Installation failed: ",
    latest: "You have the latest version.", available: "Version {} is available.", failed: "Update failed: ",
};
static RU: Strings = Strings {
    rtl: false, decimal: ',',
    tip: "LangCaret - язык у курсора", title: "LangCaret - настройки", settings: "Настройки...",
    pause: "Пауза", autostart: "Запускать вместе с Windows", exit: "Выход",
    opacity: "Непрозрачность", size: "Размер", fade: "Затухание", never: "не гаснет", after: "через {} с без набора",
    games: "Показывать в играх (слева внизу)", colors: "Цвета: нажми на язык, чтобы изменить", reset: "Сбросить всё", sample: "Так выглядит метка",
    feedback: "Отзыв", update: "Проверить обновления", wait: "Подождите...", install: "Обновить",
    offer: "Установить LangCaret на этот компьютер?\n\nДа - установить: ярлыки на рабочем столе и в меню «Пуск», запуск вместе с Windows.\nНет - просто запустить из этой папки.",
    remove: "Удалить LangCaret и его настройки?", removed: "LangCaret удалён.", install_failed: "Установить не удалось: ",
    latest: "У вас последняя версия.", available: "Доступна версия {}.", failed: "Обновить не удалось: ",
};
static UK: Strings = Strings {
    rtl: false, decimal: ',',
    tip: "LangCaret - мова біля курсора", title: "LangCaret - налаштування", settings: "Налаштування...",
    pause: "Пауза", autostart: "Запускати разом із Windows", exit: "Вихід",
    opacity: "Непрозорість", size: "Розмір", fade: "Згасання", never: "не гасне", after: "через {} с без набору",
    games: "Показувати в іграх (зліва внизу)", colors: "Кольори: натисніть на мову, щоб змінити", reset: "Скинути все", sample: "Так виглядає мітка",
    feedback: "Відгук", update: "Перевірити оновлення", wait: "Зачекайте...", install: "Оновити",
    offer: "Встановити LangCaret на цей комп'ютер?\n\nТак - встановити: ярлики на робочому столі та в меню «Пуск», запуск разом із Windows.\nНі - просто запустити з цієї теки.",
    remove: "Видалити LangCaret і його налаштування?", removed: "LangCaret видалено.", install_failed: "Не вдалося встановити: ",
    latest: "У вас остання версія.", available: "Доступна версія {}.", failed: "Оновити не вдалося: ",
};
static HE: Strings = Strings {
    rtl: true, decimal: '.',
    tip: "LangCaret - שפת המקלדת ליד הסמן", title: "LangCaret - הגדרות", settings: "הגדרות...",
    pause: "השהיה", autostart: "הפעלה עם Windows", exit: "יציאה",
    opacity: "אטימות", size: "גודל", fade: "דעיכה", never: "אף פעם", after: "אחרי {} שניות ללא הקלדה",
    games: "הצגה במשחקים (למטה משמאל)", colors: "צבעים: לחצו על שפה כדי לשנות", reset: "איפוס הכול", sample: "כך נראית התווית",
    feedback: "משוב", update: "בדיקת עדכונים", wait: "נא להמתין...", install: "לעדכן עכשיו",
    offer: "להתקין את LangCaret במחשב הזה?\n\nכן - התקנה: קיצורי דרך בשולחן העבודה ובתפריט התחל, והפעלה עם Windows.\nלא - רק להפעיל מהתיקייה הזו.",
    remove: "להסיר את LangCaret ואת ההגדרות שלו?", removed: "LangCaret הוסר.", install_failed: "ההתקנה נכשלה: ",
    latest: "מותקנת הגרסה האחרונה.", available: "גרסה {} זמינה.", failed: "העדכון נכשל: ",
};

fn pick(iso: &str) -> &'static Strings {
    match iso {
        "ru" => &RU,
        "uk" => &UK,
        "he" => &HE,
        _ => &EN,
    }
}

/// English, unless LANG_CARET_UI=ru|uk|he asks for a translation.
pub fn t() -> &'static Strings {
    static CHOSEN: OnceLock<&'static Strings> = OnceLock::new();
    CHOSEN.get_or_init(|| pick(&std::env::var("LANG_CARET_UI").unwrap_or_default()))
}
