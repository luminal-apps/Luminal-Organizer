use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    /// From a code such as `ru` or `en-GB`; English for every language without a translation.
    pub fn from_code(code: &str) -> Lang {
        if code.to_ascii_lowercase().starts_with("ru") { Lang::Ru } else { Lang::En }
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
    CanvasSoon: "Canvas preview: coming later", "Холст: появится позже";
    HistoryEmpty: "No deleted tasks", "Нет удалённых задач";
    Restored: "Restored", "Восстановлено";
    CheckDeleted: "Check the tasks to delete first", "Сначала отметьте задачи для удаления";
    AppData: "Tasks and settings", "Задачи и настройки";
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
    ImportQuestion: "Replace all tasks and settings with those from the file?", "Заменить все задачи и настройки данными из файла?";
    Replace: "Replace", "Заменить";
    GroupAdjustments: "Group adjustments", "Коррекция группы";
    TaskAdjustments: "Task adjustments", "Коррекция задачи";
    DateTime: "Date and time", "Дата и время";
    ComingLater: "Coming later", "Появится позже";
    SelectGroupOrTask: "Select a group or task first", "Сначала выберите группу или задачу";
    Name: "Name", "Название";
    Save: "Save", "Сохранить";
    Theme: "Color theme", "Цветовая тема";
    Language: "Language", "Язык";
    LanguageSystem: "Phone language", "Язык телефона";
    NewTask: "New task", "Новая задача";
    NewGroup: "New group", "Новая группа";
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

#[cfg(test)]
mod tests {
    use super::*;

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
