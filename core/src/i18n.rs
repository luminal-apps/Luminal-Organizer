use crate::{DateTime, TimeFormat};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Ru];

    /// The code of the language: `en` or `ru`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }

    /// From a code such as `ru` or `en-GB`; English for every language without a translation.
    pub fn from_code(code: &str) -> Lang {
        // Only the whole first part counts: `rue` is Rusyn, not Russian.
        let language = code.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("ru") { Lang::Ru } else { Lang::En }
    }
}

macro_rules! messages {
    ($($id:ident: $en:literal, $ru:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Msg { $($id),* }
        impl Msg {
            pub fn text(self, lang: Lang) -> &'static str {
                match (self, lang) { $((Msg::$id, Lang::En) => $en, (Msg::$id, Lang::Ru) => $ru),* }
            }
        }
    };
}

messages! {
    AppName: "Luminal Organizer", "Luminal Organizer";
    Navigator: "Navigator", "Навигатор";
    Actions: "Actions", "Операции";
    Layers: "Layers", "Слои";
    LayersSoon: "Layers: coming later", "Слои: появятся позже";
    History: "History", "История";
    Info: "Info", "Инфо";
    Settings: "Settings", "Настройки";
    Active: "Active", "Активные";
    Ideas: "Ideas", "Идеи";
    Backlog: "Backlog", "Бэклог";
    GroupWork: "Work", "Работа";
    GroupLife: "Life", "Жизнь";
    GroupHobby: "Hobby", "Хобби";
    SampleClub: "Go to English club", "Сходить в английский клуб";
    SampleCafe: "Go to mental cafe", "Сходить в ментальное кафе";
    SampleDinner: "Dinner", "Ужин";
    CanvasNoGroup: "Select a group to see its active tasks", "Выберите группу, чтобы увидеть её активные задачи";
    CanvasEmpty: "No active tasks in this group", "В этой группе нет активных задач";
    HistoryEmpty: "No deleted tasks", "Нет удалённых задач";
    Restored: "Restored", "Восстановлено";
    CheckDeleted: "Check some tasks first", "Сначала отметьте задачи";
    AppData: "App data", "Данные приложения";
    Export: "Export to a file", "Экспорт в файл";
    Import: "Import from a file", "Импорт из файла";
    Exported: "Exported", "Экспортировано";
    ExportFailed: "Couldn't write the file", "Не удалось записать файл";
    Imported: "Imported", "Импортировано";
    ImportFailed: "Couldn't open the file", "Не удалось открыть файл";
    ImportUnreadable: "This file is not an export of this app", "Этот файл не из экспорта этого приложения";
    ImportNewer: "This file is from a newer version of the app", "Этот файл из более новой версии приложения";
    ImportInFile: "In the file", "В файле";
    ImportInApp: "In the app now", "Сейчас в приложении";
    ImportQuestion: "Replace all app data with the data from the file?", "Заменить все данные приложения данными из файла?";
    Replace: "Replace", "Заменить";
    Tips: "Tips", "Советы";
    TipTask: "Double-tap a task: adjust it", "Дважды нажать на задачу: открыть коррекцию";
    TipGroup: "Double-tap a group: fold or unfold it", "Дважды нажать на группу: свернуть или развернуть";
    TipHold: "Hold a task or group and drag: reorder", "Удержать задачу или группу и перетащить: изменить порядок";
    TipButtons: ": move the selected task to Backlog, Ideas or Active", ": переместить выбранную задачу в Бэклог, Идеи или Активные";
    TipDone: "Task done: there is no special \"done\" status. If you're done with a task, just use the trash bin button. You can always restore it: the history has no limit", "Задача выполнена: особого статуса «Готово» нет. Если задача выполнена, просто нажмите кнопку с корзиной. Задачу всегда можно восстановить: история не ограничена";
    TipDragCard: "Drag a card on the canvas: move it", "Перетащить карточку на холсте: изменить её положение";
    TipTapCard: "Tap a card on the canvas: resize it or change its color", "Нажать на карточку на холсте: изменить её размер или цвет";
    TipFingers: "Two fingers on the canvas: zoom and move it", "Два пальца на холсте: масштаб и перемещение";
    TipRange: "Tap a task in History and hold another: check all between", "Нажать на задачу в Истории и удержать другую: отметить все между ними";
    Licenses: "Licenses", "Лицензии";
    // The author wants only the title of this section translated.
    CreditLook: "Look and colors: PhotoCraft and craft-libs, MIT", "Look and colors: PhotoCraft and craft-libs, MIT";
    CreditIcons: "Icons: Tabler Icons, MIT", "Icons: Tabler Icons, MIT";
    CreditFonts: "Fonts: Inter and JetBrains Mono, OFL 1.1", "Fonts: Inter and JetBrains Mono, OFL 1.1";
    CreditCode: "Code: egui and other Rust libraries, MIT, Apache 2.0 and others", "Code: egui and other Rust libraries, MIT, Apache 2.0 and others";
    LicenseTexts: "Full license texts", "Full license texts";
    GitHub: "GitHub", "GitHub";
    NoBrowser: "Couldn't open a browser", "Не удалось открыть браузер";
    GroupAdjustments: "Group adjustments", "Коррекция группы";
    TaskAdjustments: "Task adjustments", "Коррекция задачи";
    DateTime: "Date and time", "Дата и время";
    NoDate: "None", "Нет";
    ClearDate: "Set to None", "Убрать дату и время";
    SelectGroupOrTask: "Select a group or task first", "Сначала выберите группу или задачу";
    Name: "Name", "Название";
    NameContent: "Name/content", "Название/содержание";
    Save: "Save", "Сохранить";
    Theme: "Color theme", "Цветовая тема";
    Language: "Language", "Язык";
    LanguageSystem: "Phone language", "Язык телефона";
    TimeFormat: "Time format", "Формат времени";
    Hours24: "24-hour", "24-часовой";
    Hours12: "12-hour", "12-часовой";
    NewTask: "New task", "Новая задача";
    NewGroup: "New group", "Новая группа";
    DaySchedule: "Day schedule", "Расписание дня";
    Group: "Group", "Группа";
    WakeUpTime: "Wake-up time", "Время подъёма";
    Minus30: "−30 min", "−30 мин";
    Minus10: "−10 min", "−10 мин";
    Lunch: "Lunch", "Обед";
    PrepareLunch: "Prepare lunch", "Разогреть обед";
    CookLunch: "Cook lunch", "Приготовить обед";
    Dinner: "Dinner", "Ужин";
    PrepareDinner: "Prepare dinner", "Разогреть ужин";
    CookDinner: "Cook dinner", "Приготовить ужин";
    LunchCooked: "Lunch is already cooked", "Обед уже приготовлен";
    DinnerCooked: "Dinner is already cooked", "Ужин уже приготовлен";
    AfterWakingUp: "after waking up", "после подъёма";
    BeforeLunch: "before lunch", "до обеда";
    AfterLunch: "after lunch", "после обеда";
    BeforeDinner: "before dinner", "до ужина";
    ReplaceTasks: "Replace tasks", "Замена задач";
    ReplaceTasksQuestion: "This group already has these tasks. Delete them and add the new ones?", "В этой группе уже есть эти задачи. Удалить их и добавить новые?";
    ResetForm: "Reset day schedule form", "Сбросить форму расписания дня";
    Reset: "Reset", "Сбросить";
    ResetQuestion: "Reset the intervals, checkboxes and group of the day schedule? Tasks are not changed.", "Сбросить интервалы, галочки и группу в расписании дня? Задачи не изменятся.";
    ResetDone: "Day schedule reset", "Расписание дня сброшено";
    TipDay: "Actions, \"…\" menu, Day schedule: add meals and cooking, counted from your wake-up time", "Операции, меню «…», Расписание дня: добавить еду и готовку, считая от времени подъёма";
    ExpandAll: "Expand all", "Развернуть все";
    CollapseAll: "Collapse all", "Свернуть все";
    Ok: "OK", "ОК";
    Cancel: "Cancel", "Отмена";
    Delete: "Delete", "Удалить";
    Undo: "Undo", "Вернуть";
    Deleted: "Deleted", "Удалено";
    DeleteGroup: "Delete group", "Удаление группы";
    DeleteEmptyGroup: "Delete this group?", "Удалить эту группу?";
    DeleteFullGroup: "Delete this group and its tasks?", "Удалить группу вместе с задачами?";
    SelectTask: "Select a task or status first", "Сначала выберите задачу или статус";
    SelectStatus: "Select a group or status first", "Сначала выберите группу или статус";
    StatusEmpty: "No tasks in this status", "В этом статусе нет задач";
    Moved: "Moved", "Перемещено";
    SaveFailed: "Couldn't save your tasks", "Не удалось сохранить задачи";
    Recovered: "The task file was unreadable. A copy was kept.", "Файл задач не читается. Его копия сохранена.";
}

/// "1 task", "2 задачи", "5 задач".
pub fn task_count(lang: Lang, n: usize) -> String {
    let word = match lang {
        Lang::En if n == 1 => "task",
        Lang::En => "tasks",
        Lang::Ru => match (n % 10, n % 100) {
            (_, 11..=14) => "задач",
            (1, _) => "задача",
            (2..=4, _) => "задачи",
            _ => "задач",
        },
    };
    format!("{n} {word}")
}

/// "Added 4 tasks, deleted 1 task", without the second part if none were.
pub fn added_and_deleted(lang: Lang, added: usize, deleted: usize) -> String {
    // In Russian the verb agrees with the number: "удалена 1 задача", "удалено 4 задачи".
    let one = |n: usize| n % 10 == 1 && n % 100 != 11;
    let (add, delete) = match lang {
        Lang::En => ("Added", "deleted"),
        Lang::Ru => (if one(added) { "Добавлена" } else { "Добавлено" }, if one(deleted) { "удалена" } else { "удалено" }),
    };
    let text = format!("{add} {}", task_count(lang, added));
    if deleted == 0 { text } else { format!("{text}, {delete} {}", task_count(lang, deleted)) }
}

/// "7 Jan 14:00", or with the year "7 Jan 2027, 2:00 PM".
pub fn date_time(lang: Lang, format: TimeFormat, when: DateTime, with_year: bool) -> String {
    let months = match lang {
        Lang::En => ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
        Lang::Ru => ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"],
    };
    let DateTime { year, month, day, .. } = when;
    let month = months[usize::from(month) - 1];
    let year = if with_year { format!(" {year},") } else { String::new() };
    format!("{day} {month}{year} {}", time(format, when))
}

/// "14:00" or "2:00 PM".
pub fn time(format: TimeFormat, when: DateTime) -> String {
    let DateTime { hour, minute, .. } = when;
    match format {
        TimeFormat::H24 => format!("{hour:02}:{minute:02}"),
        TimeFormat::H12 => {
            let half = if hour < 12 { "AM" } else { "PM" };
            format!("{}:{minute:02} {half}", (hour + 11) % 12 + 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_without_a_translation_become_english() {
        for code in ["ru", "ru-RU", "ru_RU.UTF-8", "RU"] {
            assert_eq!(Lang::from_code(code), Lang::Ru, "{code}");
        }
        for code in ["en", "en-GB", "de", "ar-EG", "fil", "fil-PH", "rue", "C", ""] {
            assert_eq!(Lang::from_code(code), Lang::En, "{code}");
        }
    }

    #[test]
    fn dates_follow_the_language_and_the_time_format() {
        let show = |s: &str, lang, format, year| date_time(lang, format, s.parse().unwrap(), year);
        let (h24, h12) = (TimeFormat::H24, TimeFormat::H12);
        assert_eq!(show("2027-01-07T14:00", Lang::En, h24, false), "7 Jan 14:00");
        assert_eq!(show("2027-01-07T14:00", Lang::En, h12, true), "7 Jan 2027, 2:00 PM");
        assert_eq!(show("2027-05-31T09:05", Lang::Ru, h24, true), "31 мая 2027, 09:05");
        assert_eq!(show("2027-12-01T00:30", Lang::En, h12, false), "1 Dec 12:30 AM");
        assert_eq!(show("2027-12-01T12:00", Lang::En, h12, false), "1 Dec 12:00 PM");
        assert_eq!(show("2027-12-01T23:59", Lang::Ru, h12, false), "1 дек 11:59 PM");
    }

    #[test]
    fn deleted_tasks_are_mentioned_if_there_are_any() {
        assert_eq!(added_and_deleted(Lang::En, 4, 0), "Added 4 tasks");
        assert_eq!(added_and_deleted(Lang::En, 4, 1), "Added 4 tasks, deleted 1 task");
        assert_eq!(added_and_deleted(Lang::Ru, 4, 1), "Добавлено 4 задачи, удалена 1 задача");
        assert_eq!(added_and_deleted(Lang::Ru, 4, 11), "Добавлено 4 задачи, удалено 11 задач");
    }

    #[test]
    fn russian_counts_agree_with_the_number() {
        for (n, want) in [
            (0, "задач"),
            (1, "задача"),
            (3, "задачи"),
            (5, "задач"),
            (11, "задач"),
            (12, "задач"),
            (21, "задача"),
            (112, "задач"),
        ] {
            assert_eq!(task_count(Lang::Ru, n), format!("{n} {want}"));
        }
    }
}
