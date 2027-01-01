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
    pub start_hidden: &'static str,
    pub start_open: &'static str,
    pub colors: &'static str,
    pub reset: &'static str,
    pub sample: &'static str,
    pub feedback: &'static str,
    pub update: &'static str,
    pub wait: &'static str,
    pub install: &'static str,
    pub offer: &'static str,
    /// The first line is the button, the rest explains it.
    pub offer_yes: &'static str,
    pub offer_no: &'static str,
    pub remove_yes: &'static str,
    pub cancel: &'static str,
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
    start_hidden: "On start: only the icon near the clock", start_open: "On start: this window on top",
    games: "Show in games (bottom left corner)", colors: "Colors: click a language to change", reset: "Reset all", sample: "This is how the label looks",
    feedback: "Feedback", update: "Check for updates", wait: "Please wait...", install: "Update now",
    offer: "Install LangCaret on this computer?", offer_yes: "Install\nShortcuts on the desktop and in the Start menu, start with Windows",
    offer_no: "Just run it\nNothing is installed, the program runs from its folder", remove_yes: "Remove", cancel: "Cancel",
    remove: "Remove LangCaret and its settings?", removed: "LangCaret has been removed.", install_failed: "Installation failed: ",
    latest: "You have the latest version.", available: "Version {} is available.", failed: "Update failed: ",
};
static RU: Strings = Strings {
    rtl: false, decimal: ',',
    tip: "LangCaret - язык у курсора", title: "LangCaret - настройки", settings: "Настройки...",
    pause: "Пауза", autostart: "Запускать вместе с Windows", exit: "Выход",
    opacity: "Непрозрачность", size: "Размер", fade: "Затухание", never: "не гаснет", after: "через {} с без набора",
    start_hidden: "При запуске: только значок у часов", start_open: "При запуске: это окно поверх других",
    games: "Показывать в играх (слева внизу)", colors: "Цвета: нажми на язык, чтобы изменить", reset: "Сбросить всё", sample: "Так выглядит метка",
    feedback: "Отзыв", update: "Проверить обновления", wait: "Подождите...", install: "Обновить",
    offer: "Установить LangCaret на этот компьютер?", offer_yes: "Установить\nЯрлыки на рабочем столе и в меню «Пуск», запуск вместе с Windows",
    offer_no: "Просто запустить\nНичего не устанавливается, программа работает из своей папки", remove_yes: "Удалить", cancel: "Отмена",
    remove: "Удалить LangCaret и его настройки?", removed: "LangCaret удалён.", install_failed: "Установить не удалось: ",
    latest: "У вас последняя версия.", available: "Доступна версия {}.", failed: "Обновить не удалось: ",
};
static UK: Strings = Strings {
    rtl: false, decimal: ',',
    tip: "LangCaret - мова біля курсора", title: "LangCaret - налаштування", settings: "Налаштування...",
    pause: "Пауза", autostart: "Запускати разом із Windows", exit: "Вихід",
    opacity: "Непрозорість", size: "Розмір", fade: "Згасання", never: "не гасне", after: "через {} с без набору",
    start_hidden: "Під час запуску: лише значок біля годинника", start_open: "Під час запуску: це вікно поверх інших",
    games: "Показувати в іграх (зліва внизу)", colors: "Кольори: натисніть на мову, щоб змінити", reset: "Скинути все", sample: "Так виглядає мітка",
    feedback: "Відгук", update: "Перевірити оновлення", wait: "Зачекайте...", install: "Оновити",
    offer: "Встановити LangCaret на цей комп'ютер?", offer_yes: "Встановити\nЯрлики на робочому столі та в меню «Пуск», запуск разом із Windows",
    offer_no: "Просто запустити\nНічого не встановлюється, програма працює зі своєї теки", remove_yes: "Видалити", cancel: "Скасувати",
    remove: "Видалити LangCaret і його налаштування?", removed: "LangCaret видалено.", install_failed: "Не вдалося встановити: ",
    latest: "У вас остання версія.", available: "Доступна версія {}.", failed: "Оновити не вдалося: ",
};
static HE: Strings = Strings {
    rtl: true, decimal: '.',
    tip: "LangCaret - שפת המקלדת ליד הסמן", title: "LangCaret - הגדרות", settings: "הגדרות...",
    pause: "השהיה", autostart: "הפעלה עם Windows", exit: "יציאה",
    opacity: "אטימות", size: "גודל", fade: "דעיכה", never: "אף פעם", after: "אחרי {} שניות ללא הקלדה",
    start_hidden: "בהפעלה: רק הסמל ליד השעון", start_open: "בהפעלה: החלון הזה מעל האחרים",
    games: "הצגה במשחקים (למטה משמאל)", colors: "צבעים: לחצו על שפה כדי לשנות", reset: "איפוס הכול", sample: "כך נראית התווית",
    feedback: "משוב", update: "בדיקת עדכונים", wait: "נא להמתין...", install: "לעדכן עכשיו",
    offer: "להתקין את LangCaret במחשב הזה?", offer_yes: "התקנה\nקיצורי דרך בשולחן העבודה ובתפריט התחל, והפעלה עם Windows",
    offer_no: "רק להפעיל\nשום דבר לא מותקן, התוכנה פועלת מהתיקייה שלה", remove_yes: "הסרה", cancel: "ביטול",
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
