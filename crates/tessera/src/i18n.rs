// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The language Tessera speaks in its settings, its marketplace and its
//! popups. Texts are written in English where they are used; a table gives
//! them in the other languages, and a text it lacks stays English. English
//! and Russian are compiled in; a file of the `languages` directory of the
//! configuration gives another.

use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use chrono::format::{Fixed, Item, StrftimeItems};
use chrono::{Datelike, NaiveDate, NaiveDateTime, Weekday};
use gpui::{App, Global};
use serde::Deserialize;

use crate::config::config_dir;

/// The directory of the language files, within the configuration and
/// beside the program.
const DIRECTORY: &str = "languages";

/// The language files compiled in, by their codes, so that a program an
/// update replaced has the texts it was built with.
const BUNDLED: [(&str, &str); 4] = [
    ("de", include_str!("../../../languages/de.toml")),
    ("es", include_str!("../../../languages/es.toml")),
    ("fr", include_str!("../../../languages/fr.toml")),
    ("uk", include_str!("../../../languages/uk.toml")),
];

/// Where language files are looked for before the ones compiled in.
fn of_user() -> Option<PathBuf> {
    config_dir().map(|directory| directory.join(DIRECTORY))
}

/// Where they are looked for after those: the directory the program lies
/// in.
fn beside() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    Some(program.parent()?.join(DIRECTORY))
}

/// A language of the user interface, named in the configuration by its
/// letters: `en`, `ru`, or the name of a language file without `.toml`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "String")]
pub enum Language {
    #[default]
    English,
    Russian,
    /// One that a language file gives.
    File(&'static Tongue),
}

impl Global for Language {}

impl From<String> for Language {
    /// The language the configuration calls `code`; English, with a
    /// report, where there is none.
    fn from(code: String) -> Self {
        Self::named(&code).unwrap_or_else(|| {
            report!("there is no language `{code}`: no file {DIRECTORY}/{code}.toml can be used");
            Self::English
        })
    }
}

/// What a language file holds.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct TongueFile {
    /// What the language calls itself.
    name: String,
    /// The months as a calendar is headed by them.
    months: Option<[String; 12]>,
    /// The months as they follow a day; `months` where it is absent.
    months_of: Option<[String; 12]>,
    short_months: Option<[String; 12]>,
    /// The days of the week, Monday first.
    weekdays: Option<[String; 7]>,
    short_weekdays: Option<[String; 7]>,
    /// The English texts and what they are in the language.
    #[serde(default)]
    texts: HashMap<String, String>,
}

/// A language read from a file. It is kept for as long as Tessera runs.
#[derive(Debug)]
pub struct Tongue {
    code: String,
    file: TongueFile,
}

impl PartialEq for Tongue {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}

impl Eq for Tongue {}

impl Hash for Tongue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.code.hash(state);
    }
}

/// The language files read so far, each with the time it was written at.
static TONGUES: Mutex<Vec<(SystemTime, &'static Tongue)>> = Mutex::new(Vec::new());

/// Where a language is read from.
enum Source {
    File(PathBuf),
    Bundled(&'static str),
}

impl Tongue {
    /// The language of the file `code` names, read again if the file was
    /// written since; a file that cannot be used is reported.
    fn read(code: &str) -> Option<&'static Self> {
        // A code is a file name, never a path.
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
        if code.is_empty() || !code.chars().all(plain) {
            return None;
        }
        let file = format!("{code}.toml");
        let found = |directory: Option<PathBuf>| {
            let path = directory?.join(&file);
            let written = fs::metadata(&path).and_then(|file| file.modified()).ok()?;
            Some((written, Source::File(path)))
        };
        let bundled = || {
            let (_, text) = BUNDLED.into_iter().find(|(known, _)| *known == code)?;
            Some((SystemTime::UNIX_EPOCH, Source::Bundled(text)))
        };
        let (written, source) = found(of_user())
            .or_else(bundled)
            .or_else(|| found(beside()))?;
        let mut tongues = TONGUES.lock().ok()?;
        let known =
            |&&(at, tongue): &&(SystemTime, &'static Self)| at == written && tongue.code == code;
        if let Some(&(_, tongue)) = tongues.iter().find(known) {
            return Some(tongue);
        }
        let text = match &source {
            Source::Bundled(text) => (*text).to_owned(),
            Source::File(path) => fs::read_to_string(path)
                .map_err(|error| report!("{}: {error}", path.display()))
                .ok()?,
        };
        let tongue = Self::parse(code, &text)
            .map_err(|error| report!("the language `{code}`: {error}"))
            .ok()?;
        // The texts are handed out for good, so the language stays.
        let tongue: &'static Self = Box::leak(Box::new(tongue));
        tongues.retain(|(_, other)| other.code != code);
        tongues.push((written, tongue));
        Some(tongue)
    }

    fn parse(code: &str, text: &str) -> Result<Self, toml::de::Error> {
        Ok(Self {
            code: code.to_owned(),
            file: toml::from_str(text)?,
        })
    }
}

/// A word of the calendar.
#[derive(Clone, Copy)]
enum Word {
    /// A month as a calendar is headed by it.
    Month,
    /// A month as it follows a day.
    MonthOf,
    ShortMonth,
    Weekday,
    ShortWeekday,
}

impl Language {
    /// The languages compiled in.
    const BUILTIN: [Self; 2] = [Self::English, Self::Russian];

    /// The language in use.
    pub fn of(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    /// The language the configuration calls `code`.
    pub fn named(code: &str) -> Option<Self> {
        let builtin = Self::BUILTIN.into_iter().find(|known| known.code() == code);
        builtin.or_else(|| Tongue::read(code).map(Self::File))
    }

    /// Every language there is to choose: the ones compiled in, then the
    /// ones of the language files, by name of file.
    pub fn installed() -> Vec<Self> {
        let entries = { of_user().into_iter().chain(beside()) }
            .filter_map(|directory| fs::read_dir(directory).ok())
            .flatten();
        let mut codes: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "toml")
            })
            .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
            .chain(BUNDLED.map(|(code, _)| code.to_owned()))
            .filter(|code| Self::BUILTIN.iter().all(|known| known.code() != code))
            .collect();
        codes.sort();
        codes.dedup();
        let files = codes.iter().filter_map(|code| Tongue::read(code));
        let mut all = Self::BUILTIN.to_vec();
        all.extend(files.map(Self::File));
        all
    }

    /// What the configuration calls it.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Russian => "ru",
            Self::File(tongue) => &tongue.code,
        }
    }

    /// What it calls itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Russian => "Русский",
            Self::File(tongue) => &tongue.file.name,
        }
    }

    /// `text` in this language, or as it is where the table lacks it.
    pub fn say(self, text: &'static str) -> &'static str {
        self.found(text).unwrap_or(text)
    }

    /// As [`Language::say`], for a text that a layout holds.
    pub fn said(self, text: &str) -> String {
        self.found(text).unwrap_or(text).to_owned()
    }

    fn found(self, text: &str) -> Option<&'static str> {
        let table = match self {
            Self::English => return None,
            Self::Russian => russian(),
            Self::File(tongue) => return tongue.file.texts.get(text).map(String::as_str),
        };
        table.get(text).copied()
    }

    /// `text` in this language, or as it is where the table lacks it, for
    /// a text that is read from a file rather than written in the code,
    /// such as the label a setting is declared with.
    pub fn translate(self, text: &str) -> String {
        self.found(text).unwrap_or(text).to_owned()
    }

    /// Whether it has `text`.
    #[cfg(test)]
    pub fn has(self, text: &str) -> bool {
        self.found(text).is_some()
    }

    /// The word for days as it follows the number `count`.
    pub fn days(self, count: u64) -> &'static str {
        let few = matches!(count % 10, 2..=4) && !matches!(count % 100, 12..=14);
        let one = match self.code() {
            "ru" | "uk" if few => return self.say("days (2 to 4)"),
            "ru" | "uk" => count % 10 == 1 && count % 100 != 11,
            _ => count == 1,
        };
        self.say(if one { "day" } else { "days" })
    }

    /// The word of the calendar with the number `index`, counted from
    /// January or Monday as 0; `None` where it is the English one.
    fn word(self, word: Word, index: usize) -> Option<&'static str> {
        let tongue = match self {
            Self::English => return None,
            Self::Russian => {
                return Some(match word {
                    Word::Month => RUSSIAN_MONTHS[index],
                    Word::MonthOf => RUSSIAN_MONTHS_OF[index],
                    Word::ShortMonth => RUSSIAN_SHORT_MONTHS[index],
                    Word::Weekday => RUSSIAN_LONG_WEEKDAYS[index],
                    Word::ShortWeekday => RUSSIAN_WEEKDAYS[index],
                });
            }
            Self::File(tongue) => &tongue.file,
        };
        let words: Option<&'static [String]> = match word {
            Word::Month => tongue.months.as_ref().map(|words| &words[..]),
            Word::MonthOf => { tongue.months_of.as_ref() }
                .or(tongue.months.as_ref())
                .map(|words| &words[..]),
            Word::ShortMonth => tongue.short_months.as_ref().map(|words| &words[..]),
            Word::Weekday => tongue.weekdays.as_ref().map(|words| &words[..]),
            Word::ShortWeekday => tongue.short_weekdays.as_ref().map(|words| &words[..]),
        };
        Some(words?.get(index)?.as_str())
    }

    /// The month `date` is in and its year, as a calendar is headed.
    pub fn month(self, date: NaiveDate) -> String {
        match self.word(Word::Month, date.month0() as usize) {
            Some(month) => format!("{month} {}", date.year()),
            None => date.format("%B %Y").to_string(),
        }
    }

    /// The moment `now` written after the `strftime` pattern `format`, the
    /// names of days and months in this language.
    pub fn moment(self, now: NaiveDateTime, format: &str) -> String {
        let items = StrftimeItems::new(format).map(|item| {
            let (day, month) = (
                now.weekday().num_days_from_monday() as usize,
                now.month0() as usize,
            );
            let named = match &item {
                Item::Fixed(Fixed::ShortWeekdayName) => self.word(Word::ShortWeekday, day),
                Item::Fixed(Fixed::LongWeekdayName) => self.word(Word::Weekday, day),
                Item::Fixed(Fixed::ShortMonthName) => self.word(Word::ShortMonth, month),
                Item::Fixed(Fixed::LongMonthName) => self.word(Word::MonthOf, month),
                _ => None,
            };
            named.map_or(item, Item::Literal)
        });
        now.format_with_items(items).to_string()
    }

    /// A day of the week in a few letters.
    pub fn weekday(self, day: Weekday) -> String {
        let named = self.word(Word::ShortWeekday, day.num_days_from_monday() as usize);
        named.map_or_else(|| day.to_string(), str::to_owned)
    }
}

/// What [`RUSSIAN`] says, by the English text: a page of settings looks up
/// hundreds of texts for each frame.
fn russian() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    TABLE.get_or_init(|| RUSSIAN.iter().copied().collect())
}

const RUSSIAN_MONTHS: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];

/// As a date names its month: the day "of" it.
const RUSSIAN_MONTHS_OF: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

const RUSSIAN_SHORT_MONTHS: [&str; 12] = [
    "янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
];

/// From Monday on.
const RUSSIAN_LONG_WEEKDAYS: [&str; 7] = [
    "понедельник",
    "вторник",
    "среда",
    "четверг",
    "пятница",
    "суббота",
    "воскресенье",
];

/// From Monday on.
const RUSSIAN_WEEKDAYS: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];

const RUSSIAN: &[(&str, &str)] = &[
    // The notifications and the problems.
    ("Notifications", "Уведомления"),
    ("No notifications", "Уведомлений нет"),
    ("Clear all", "Очистить"),
    ("Banners", "Баннеры"),
    ("Do not disturb", "Не беспокоить"),
    ("Seconds shown", "Секунд на экране"),
    (
        "Keep the history on this computer",
        "Хранить историю на компьютере",
    ),
    ("Volume flyout", "Индикатор громкости"),
    ("Privacy", "Приватность"),
    ("Network speed", "Скорость сети"),
    ("Problems", "Проблемы"),
    ("No problem is on record", "Проблем не записано"),
    ("now", "сейчас"),
    ("min", "мин"),
    ("h", "ч"),
    ("d", "д"),
    // The sound.
    ("No audio", "Нет звука"),
    ("No audio output", "Нет устройства вывода"),
    ("No microphone", "Нет микрофона"),
    ("Applications", "Приложения"),
    ("System sounds", "Системные звуки"),
    (
        "No application plays sound",
        "Ни одно приложение не играет звук",
    ),
    ("Output", "Вывод"),
    ("In use", "Используется"),
    // The connections.
    ("Connections", "Подключения"),
    ("Nothing is connected", "Нет подключений"),
    ("Internet", "Интернет"),
    ("No internet", "Без интернета"),
    ("Not connected", "Не подключено"),
    ("Connecting", "Подключение"),
    ("Connected", "Подключено"),
    ("Disconnecting", "Отключение"),
    (
        "Add a VPN in the Windows settings",
        "Добавить VPN в параметрах Windows",
    ),
    ("Network settings", "Параметры сети"),
    // The search of the launcher.
    ("Wi-Fi", "Wi-Fi"),
    ("Display", "Дисплей"),
    ("Night light", "Ночной свет"),
    ("Sound", "Звук"),
    ("Power and battery", "Питание и батарея"),
    ("Storage", "Память устройства"),
    ("Bluetooth and devices", "Bluetooth и устройства"),
    ("Printers and scanners", "Принтеры и сканеры"),
    ("Mouse", "Мышь"),
    ("Network and internet", "Сеть и Интернет"),
    ("Personalization", "Персонализация"),
    ("Background", "Фон"),
    ("Colors", "Цвета"),
    ("Lock screen", "Экран блокировки"),
    ("Installed apps", "Установленные приложения"),
    ("Default apps", "Приложения по умолчанию"),
    ("Startup apps", "Автозагрузка"),
    ("Your account", "Учётная запись"),
    ("Sign-in options", "Варианты входа"),
    ("Date and time", "Дата и время"),
    ("Language and region", "Язык и регион"),
    ("Typing", "Ввод"),
    ("Accessibility", "Специальные возможности"),
    ("Privacy and security", "Конфиденциальность и защита"),
    ("Windows Update", "Центр обновления Windows"),
    ("About this computer", "О системе"),
    ("Nothing matches", "Ничего не найдено"),
    ("Search applications", "Поиск приложений"),
    // The Wi-Fi networks and the Bluetooth devices.
    ("Joining", "Подключение…"),
    ("Saved", "Сохранена"),
    (
        "Not saved; join it in the Windows settings first",
        "Не сохранена; сначала подключитесь в параметрах Windows",
    ),
    ("Open network", "Открытая сеть"),
    ("Asks for a password", "Нужен пароль"),
    ("Password", "Пароль"),
    ("Join", "Подключиться"),
    (
        "Right-click again to forget it",
        "Правый щелчок ещё раз — забыть сеть",
    ),
    (
        "A password has 8 to 63 Latin characters",
        "В пароле от 8 до 63 латинских символов",
    ),
    ("The network was not joined", "Подключиться не удалось"),
    (
        "The network was not joined; check the password",
        "Подключиться не удалось; проверьте пароль",
    ),
    ("Looking for networks", "Поиск сетей"),
    (
        "This machine has no Wi-Fi adapter",
        "В компьютере нет адаптера Wi-Fi",
    ),
    ("Wi-Fi is switched off", "Wi-Fi выключен"),
    ("No network is in reach", "Сетей поблизости нет"),
    ("Empty", "Пусто"),
    (
        "Tessera keeps no workspaces of its own",
        "Своих рабочих столов Tessera не ведёт",
    ),
    ("Looking for devices", "Поиск устройств"),
    (
        "No Bluetooth device is paired",
        "Нет сопряжённых устройств Bluetooth",
    ),
    ("was", "было"),
    // Settings: the parts.
    ("Bars and dock", "Панели и док"),
    ("Start and search", "Пуск и поиск"),
    ("Windows and keys", "Окна и клавиши"),
    ("Marketplace", "Каталог"),
    ("Widgets on the bars", "Виджеты на панелях"),
    ("How the widgets look", "Вид виджетов"),
    ("What it shows", "Что он показывает"),
    ("Player", "Плеер"),
    ("Search settings", "Поиск настроек"),
    ("Nothing was found.", "Ничего не найдено."),
    ("Your own", "Своё"),
    ("Your desktop now", "Ваш рабочий стол сейчас"),
    ("General", "Общие"),
    ("Bars", "Панели"),
    ("Desktop", "Рабочий стол"),
    ("Home", "Домашняя папка"),
    ("Documents", "Документы"),
    ("Downloads", "Загрузки"),
    ("Pictures", "Изображения"),
    ("Music", "Музыка"),
    ("Videos", "Видео"),
    (
        "This display does not let its brightness be set",
        "Этот экран не даёт менять яркость",
    ),
    // Settings: the cards of the desktop.
    ("Cards", "Карточки"),
    ("Card", "Карточка"),
    (
        "Panels of widgets that lie on the desktop, below every window.",
        "Панели с виджетами, которые лежат на рабочем столе под всеми окнами.",
    ),
    ("Add a card", "Добавить карточку"),
    ("Remove the card", "Убрать карточку"),
    ("Place", "Место"),
    ("Top left", "Сверху слева"),
    ("Top right", "Сверху справа"),
    ("Bottom left", "Снизу слева"),
    ("Bottom right", "Снизу справа"),
    ("In the center", "По центру"),
    ("Displays", "Экраны"),
    ("All displays", "Все экраны"),
    ("Primary display", "Основной экран"),
    ("Width", "Ширина"),
    ("Height", "Высота"),
    ("Horizontal distance", "Отступ по горизонтали"),
    ("Vertical distance", "Отступ по вертикали"),
    ("Widgets of the card", "Виджеты карточки"),
    ("Widgets", "Виджеты"),
    ("Dock", "Док"),
    ("Tray", "Трей"),
    ("Windows", "Окна"),
    ("Themes", "Темы"),
    ("Extensions", "Расширения"),
    ("Extension", "Расширение"),
    ("Windows of every display", "Окна со всех экранов"),
    ("Appearance", "Оформление"),
    ("Brightness", "Яркость"),
    ("Command", "Команда"),
    ("Show desktop", "Показать рабочий стол"),
    ("Window title", "Заголовок окна"),
    ("Keyboard layout", "Раскладка"),
    ("Label", "Надпись"),
    ("Now playing", "Сейчас играет"),
    ("Power plan", "Схема питания"),
    ("Recycle Bin", "Корзина"),
    ("Updates", "Обновления"),
    ("Account", "Учётная запись"),
    ("Volume", "Громкость"),
    ("Quit", "Выйти"),
    ("Quit Tessera", "Закрыть Tessera"),
    ("Restart Tessera", "Перезапустить Tessera"),
    ("Updating", "Обновление"),
    ("Settings", "Настройки"),
    // Settings: the cards.
    ("Arrangement", "Расположение"),
    (
        "Replaces the bars and popups of the layout; pinned applications stay.",
        "Заменяет панели и попапы раскладки; закреплённые приложения остаются.",
    ),
    ("Language", "Язык"),
    (
        "Of the settings, the marketplace, the calendar, the clock and the notifications.",
        "Язык настроек, маркетплейса, календаря, часов и уведомлений.",
    ),
    ("Windows key", "Клавиша Windows"),
    ("Contrast", "Контраст"),
    (
        "Keep text readable (WCAG 2.1 AA)",
        "Держать текст читаемым (WCAG 2.1 AA)",
    ),
    (
        "The Windows key opens the launcher",
        "Клавиша Windows открывает лаунчер",
    ),
    ("Theme", "Тема"),
    ("Built-in", "Встроенная"),
    ("Windows accent", "Акцент Windows"),
    ("Pinned applications", "Закреплённые приложения"),
    ("Nothing is pinned.", "Ничего не закреплено."),
    ("Add", "Добавить"),
    // Arranging the widgets on the bars.
    ("Done", "Готово"),
    ("By hand", "Вручную"),
    ("Arrange on the bars", "Расставить на панелях"),
    (
        "Drag a widget to another place of its bar, or off the bar to take it out; the plus adds one.",
        "Перетащите виджет на другое место его панели или за панель, чтобы убрать; плюс добавляет новый.",
    ),
    ("Start", "Начало"),
    ("Center", "Центр"),
    ("End", "Конец"),
    ("Top bar", "Верхняя панель"),
    ("Bottom bar", "Нижняя панель"),
    ("Hiding", "Скрытие"),
    ("Always shown", "Всегда видна"),
    ("Hides by itself", "Скрывается сама"),
    ("Hides under windows", "Скрывается под окнами"),
    ("every display", "все экраны"),
    ("the primary display", "основной экран"),
    (
        "None of the widgets set here is in the layout.",
        "Виджетов, которые настраиваются здесь, нет в раскладке.",
    ),
    // Settings: options of widgets.
    ("Clock", "Часы"),
    ("Format", "Формат"),
    ("Calendar", "Календарь"),
    ("Week starts on", "Неделя начинается с"),
    ("Monday", "понедельника"),
    ("Sunday", "воскресенья"),
    ("Processor", "Процессор"),
    ("Memory", "Память"),
    ("Battery", "Батарея"),
    ("Style", "Вид"),
    ("Controls", "Элементы управления"),
    ("As the theme", "Как в теме"),
    ("Show less", "Свернуть"),
    ("Wave", "Волна"),
    ("Text", "Текст"),
    ("Shows", "Показывает"),
    ("Percent", "Проценты"),
    ("Gigabytes", "Гигабайты"),
    ("Network", "Сеть"),
    ("Name", "Имя"),
    ("Icon", "Значок"),
    ("Start menu", "Меню «Пуск»"),
    ("Columns", "Столбцы"),
    ("Icons shown", "Значков видно"),
    ("All", "Все"),
    ("Descriptions under the pointer", "Подсказки под указателем"),
    ("Tiling", "Тайлинг"),
    ("Tile windows", "Раскладывать окна"),
    ("Layout", "Раскладка"),
    ("Master", "Главное окно"),
    ("Rows", "Строки"),
    ("Grid", "Сетка"),
    ("Monocle", "Одно окно"),
    ("Gap", "Отступ"),
    ("Border of the window in front", "Рамка активного окна"),
    ("Window switcher", "Переключатель окон"),
    ("Window previews", "Миниатюры окон"),
    ("Workspaces", "Рабочие столы"),
    ("Own workspaces", "Свои рабочие столы"),
    ("Keys with a digit", "Клавиши с цифрой"),
    ("Default", "По умолчанию"),
    // The marketplace.
    ("Refresh", "Обновить"),
    ("Install", "Установить"),
    ("Update", "Обновить"),
    ("Remove", "Удалить"),
    ("Cancel", "Отмена"),
    ("Allow and install", "Разрешить и установить"),
    ("Downloading…", "Загрузка…"),
    ("Reading the registries…", "Читаю реестры…"),
    (
        "The registries offer no extensions",
        "Реестры не предлагают расширений",
    ),
    (
        "The registries offer no themes",
        "Реестры не предлагают тем",
    ),
    (
        "Deletes the extension and what it remembered.",
        "Удаляет расширение и всё, что оно запомнило.",
    ),
    ("Deletes the theme file.", "Удаляет файл темы."),
    (
        "A theme changes how Tessera looks and nothing else.",
        "Тема меняет только внешний вид Tessera.",
    ),
    ("From the registries", "Из реестров"),
    ("Installed", "Установлено"),
    ("Installed by hand", "Установлено вручную"),
    ("Widgets for the layout:", "Виджеты для раскладки:"),
    (
        "Asks for nothing beyond showing its widgets.",
        "Не просит ничего, кроме показа своих виджетов.",
    ),
    ("Asks to", "Просит разрешения"),
    ("and to", "и"),
    ("contact", "обращаться к"),
    ("read", "читать"),
    ("be told of the devices", "узнавать об устройствах"),
    // Settings: what is said beside the choices.
    ("Off", "Выкл."),
    ("Keys", "Клавиши"),
    ("Task View", "Обзор задач"),
    ("Windows of the program", "Окна программы"),
    ("Quick settings", "Быстрые настройки"),
    ("Hot corners", "Активные углы"),
    ("Keys of a Mac", "Клавиши как на Mac"),
    (
        "Alt does what Command does on a Mac",
        "Alt работает как Command на Mac",
    ),
    (
        "Key combinations Tessera answers wherever they are pressed.",
        "Сочетания клавиш, на которые Tessera отвечает, где бы их ни нажали.",
    ),
    ("No key combination is set.", "Сочетаний нет."),
    ("Combination", "Сочетание"),
    ("Press the keys…", "Нажмите клавиши…"),
    (
        "Hold Ctrl, Alt or Win, then press a key.",
        "Зажмите Ctrl, Alt или Win и нажмите клавишу.",
    ),
    ("Opens", "Открывает"),
    ("Side", "Сторона"),
    ("Order", "Порядок"),
    ("Number", "Номер"),
    (
        "These are not keys Tessera can hold.",
        "Tessera не может занять такие клавиши.",
    ),
    (
        "The file asks it for what Tessera does not know.",
        "В файле указано то, чего Tessera не знает.",
    ),
    (
        "A combination above presses the same keys.",
        "Такое же сочетание уже есть выше.",
    ),
    (
        "Windows, another program or the workspaces hold these keys.",
        "Эти клавиши заняты Windows, другой программой или рабочими столами.",
    ),
    ("Add a key", "Добавить сочетание"),
    ("Does", "Действие"),
    ("Popup", "Попап"),
    ("Focus", "Фокус"),
    ("Move", "Перенос"),
    ("Program", "Программа"),
    ("Next", "Следующий"),
    ("Previous", "Предыдущий"),
    ("Left", "Влево"),
    ("Right", "Вправо"),
    ("Up", "Вверх"),
    ("Down", "Вниз"),
    // The file manager.
    ("File manager", "Файловый менеджер"),
    ("Files", "Файлы"),
    ("Drives", "Диски"),
    ("New tab", "Новая вкладка"),
    ("Two panes", "Две панели"),
    ("Clear the selection", "Снять выделение"),
    ("Forward", "Вперёд"),
    ("Sidebar", "Боковая панель"),
    ("Create", "Создать"),
    ("Open folders in Tessera", "Открывать папки в Tessera"),
    ("Filter", "Фильтр"),
    ("This PC", "Этот компьютер"),
    ("New folder", "Новая папка"),
    ("Paste", "Вставить"),
    ("Open in terminal", "Открыть в терминале"),
    ("Show hidden files", "Показывать скрытые файлы"),
    ("Properties", "Свойства"),
    ("Open", "Открыть"),
    ("Open in new window", "Открыть в новом окне"),
    ("Cut", "Вырезать"),
    ("Copy", "Копировать"),
    ("Copy path", "Копировать путь"),
    ("Rename", "Переименовать"),
    ("Delete", "Удалить"),
    ("Show in Explorer", "Показать в Проводнике"),
    ("Places", "Места"),
    ("Modified", "Изменён"),
    ("Type", "Тип"),
    ("Size", "Размер"),
    ("free of", "свободно из"),
    ("items", "элем."),
    ("selected", "выбрано"),
    ("Reading…", "Чтение…"),
    ("This folder cannot be read", "Эту папку нельзя прочитать"),
    ("This folder is empty", "Папка пуста"),
    // Settings: keys that name an action.
    ("Action", "Действие"),
    // Tessera as the shell of the session (shell-host).
    ("Shell of the session", "Оболочка сеанса"),
    (
        "Tessera is the shell of this session.",
        "Tessera — оболочка этого сеанса.",
    ),
    (
        "Tessera runs beside Explorer.",
        "Tessera работает рядом с Проводником.",
    ),
    (
        "At the next sign-in Windows starts Tessera.",
        "При следующем входе Windows запустит Tessera.",
    ),
    (
        "At the next sign-in Windows starts Explorer.",
        "При следующем входе Windows запустит Проводник.",
    ),
    (
        "At the next sign-in Windows starts another program:",
        "При следующем входе Windows запустит другую программу:",
    ),
    (
        "A policy of this computer names the shell; only an administrator can change it.",
        "Оболочку задаёт политика этого компьютера; изменить её может только администратор.",
    ),
    (
        "Windows is told to read the shell of the computer. It is widely reported to read the one of the user all the same; that is not certain on this computer.",
        "Windows настроена читать оболочку компьютера. По многим сообщениям, она всё равно читает оболочку пользователя; на этом компьютере это не проверено.",
    ),
    (
        "A change takes effect at the next sign-in.",
        "Изменение вступит в силу при следующем входе.",
    ),
    ("Make Tessera the shell", "Сделать Tessera оболочкой"),
    (
        "Give the shell back to Explorer",
        "Вернуть оболочку Проводнику",
    ),
    (
        "Hand this session to Explorer now",
        "Передать этот сеанс Проводнику сейчас",
    ),
    (
        "Ctrl+Win+Alt+E starts Task Manager and hands the session to Explorer; Ctrl+Win+Alt+R starts Tessera again.",
        "Ctrl+Win+Alt+E запускает диспетчер задач и передаёт сеанс Проводнику; Ctrl+Win+Alt+R перезапускает Tessera.",
    ),
    // Startup applications (startup-apps).
    ("Registry, all users", "Реестр, все пользователи"),
    (
        "Registry, all users, 32-bit",
        "Реестр, все пользователи, 32 бита",
    ),
    ("Policy, all users", "Политика, все пользователи"),
    ("Registry, this user", "Реестр, этот пользователь"),
    ("Policy, this user", "Политика, этот пользователь"),
    (
        "Startup folder, all users",
        "Папка автозагрузки, все пользователи",
    ),
    (
        "Startup folder, this user",
        "Папка автозагрузки, этот пользователь",
    ),
    ("Store app", "Приложение из Store"),
    ("Set by policy", "Задано политикой"),
    (
        "Changing this for all users needs Tessera to run as administrator.",
        "Чтобы изменить это для всех пользователей, Tessera нужно запустить от имени администратора.",
    ),
    (
        "No other program starts with Windows.",
        "Больше ни одна программа не запускается вместе с Windows.",
    ),
    (
        "Tessera starts none of them, as [startup] says run = false.",
        "Tessera не запускает ни одну из них: в [startup] указано run = false.",
    ),
    (
        "Explorer starts them while it is the shell.",
        "Их запускает Проводник, пока он — оболочка.",
    ),
    // The file manager: tabs, panes, places, views, search and renaming.
    ("Open in new tab", "Открыть в новой вкладке"),
    ("Copy to the other pane", "Копировать в другую панель"),
    ("Move to the other pane", "Переместить в другую панель"),
    ("Quick access", "Быстрый доступ"),
    (
        "Pin to Quick access",
        "Закрепить на панели быстрого доступа",
    ),
    (
        "Unpin from Quick access",
        "Открепить от панели быстрого доступа",
    ),
    ("Details", "Таблица"),
    ("List", "Список"),
    ("Tiles", "Плитка"),
    ("Large icons", "Крупные значки"),
    ("No groups", "Без группировки"),
    ("Group by type", "Группировать по типу"),
    ("Group by date", "Группировать по дате"),
    ("Folder", "Папка"),
    ("File", "Файл"),
    ("Today", "Сегодня"),
    ("Yesterday", "Вчера"),
    ("Earlier this week", "Ранее на этой неделе"),
    ("Last week", "На прошлой неделе"),
    ("Earlier this month", "Ранее в этом месяце"),
    ("Last month", "В прошлом месяце"),
    ("Earlier this year", "Ранее в этом году"),
    ("A long time ago", "Давно"),
    ("Unknown date", "Дата неизвестна"),
    ("Recent files", "Последние файлы"),
    ("Select all", "Выделить все"),
    ("Select by pattern", "Выделить по шаблону"),
    ("Invert selection", "Обратить выделение"),
    (
        "Patterns to select, as *.jpg; IMG_????.*",
        "Шаблоны для выделения, например *.jpg; IMG_????.*",
    ),
    ("Search results in", "Результаты поиска в"),
    ("Search results", "Результаты поиска"),
    ("Searching…", "Поиск…"),
    (
        "found by the Windows Search index",
        "найдено по индексу Windows Search",
    ),
    ("found by reading the folders", "найдено чтением папок"),
    ("the first shown", "показаны первые"),
    ("Open file location", "Расположение файла"),
    ("Nothing was found", "Ничего не найдено"),
    ("Rename all", "Переименовать все"),
    ("New name, # for the number", "Новое имя, # вместо номера"),
    ("Find", "Найти"),
    ("Replace with", "Заменить на"),
    ("No name changes", "Ни одно имя не меняется"),
    ("cannot be the name of a file", "не может быть именем файла"),
    ("would be the name of two files", "досталось бы двум файлам"),
    (
        "is the name of something else here",
        "уже носит здесь другой объект",
    ),
    // files-verbs-extras: the menu of the Recycle Bin.
    ("Restore all items", "Восстановить все объекты"),
    ("Empty the Recycle Bin", "Очистить корзину"),
    (
        "Move every item in the Recycle Bin back to the folder it was deleted from?",
        "Вернуть все объекты из корзины в папки, из которых они были удалены?",
    ),
    // The runners of the launcher, the runner and the Run dialog.
    ("Calculator", "Калькулятор"),
    ("Runs in a terminal", "Выполняется в терминале"),
    ("Opens the address", "Открывает адрес"),
    ("Opens the folder", "Открывает папку"),
    ("Runs the program", "Запускает программу"),
    ("Opens the file", "Открывает файл"),
    ("Copies the character", "Копирует символ"),
    ("Opened lately", "Недавно открытый"),
    ("Session and power", "Сеанс и питание"),
    ("Exchange rates are unavailable", "Курсы валют недоступны"),
    (
        "{} · rate of the European Central Bank of {}",
        "{} · курс Европейского центрального банка на {}",
    ),
    (
        "Exchange rates are being fetched…",
        "Курсы валют загружаются…",
    ),
    ("European Central Bank", "Европейский центральный банк"),
    ("Fetching them is switched off", "Их загрузка отключена"),
    ("They could not be fetched", "Их не удалось загрузить"),
    (
        "The European Central Bank gives no rate for this currency",
        "Европейский центральный банк не даёт курса этой валюты",
    ),
    ("Search {} for “{}”", "Найти в {} «{}»"),
    ("Search on the web", "Поиск в интернете"),
    ("Search the web for “{}”", "Найти в интернете «{}»"),
    ("Switch to the window", "Перейти к окну"),
    ("Ends the process {} at once", "Сразу завершает процесс {}"),
    (
        "Ends its {} processes at once",
        "Сразу завершает его процессы: {}",
    ),
    (
        "A program, a folder, a document or an address",
        "Программа, папка, документ или адрес",
    ),
    (
        "Windows cannot open “{}”.",
        "Windows не удаётся открыть «{}».",
    ),
    ("Run a command", "Выполнить команду"),
    (
        "Type the name of a program, a folder, a document or an address to open it. Ctrl+Shift+Enter runs it as an administrator.",
        "Введите имя программы, папки, документа или адрес, чтобы открыть их. Ctrl+Shift+Enter запускает от имени администратора.",
    ),
    ("As administrator", "От имени администратора"),
    ("Browse for a file…", "Выбрать файл…"),
    ("Search, calculate, run…", "Искать, считать, запускать…"),
    (
        "Press Enter again to confirm",
        "Нажмите Enter ещё раз для подтверждения",
    ),
    (
        "Applications, windows, commands, calculations and more",
        "Приложения, окна, команды, вычисления и не только",
    ),
    ("VPN", "VPN"),
    ("Taskbar", "Панель задач"),
    ("Fonts", "Шрифты"),
    ("Multitasking", "Многозадачность"),
    ("Touchpad", "Сенсорная панель"),
    ("Pen and Windows Ink", "Перо и Windows Ink"),
    ("AutoPlay", "Автозапуск"),
    ("USB", "USB"),
    ("Cameras", "Камеры"),
    ("Ethernet", "Ethernet"),
    ("Airplane mode settings", "Параметры режима «в самолёте»"),
    ("Proxy", "Прокси-сервер"),
    (
        "Advanced network settings",
        "Дополнительные сетевые параметры",
    ),
    ("Data usage", "Использование данных"),
    ("Graphics", "Графика"),
    ("Optional features", "Дополнительные компоненты"),
    ("Apps for websites", "Приложения для веб-сайтов"),
    ("Video playback", "Воспроизведение видео"),
    ("Email and accounts", "Электронная почта и учётные записи"),
    ("Family", "Семья"),
    ("Windows Backup", "Архивация Windows"),
    ("Other users", "Другие пользователи"),
    (
        "Access work or school",
        "Доступ к учётной записи места работы или учебного заведения",
    ),
    ("Game Bar", "Игровая панель"),
    ("Game Mode", "Игровой режим"),
    ("Captures", "Клипы"),
    ("Text size", "Размер текста"),
    ("Visual effects", "Визуальные эффекты"),
    ("Mouse pointer and touch", "Указатель мыши и сенсорный ввод"),
    ("Magnifier", "Экранная лупа"),
    ("Color filters", "Цветовые фильтры"),
    ("Narrator", "Экранный диктор"),
    ("Speech", "Речь"),
    ("Captions", "Субтитры"),
    ("Location permissions", "Разрешения на расположение"),
    ("Camera permissions", "Разрешения для камеры"),
    ("Microphone permissions", "Разрешения для микрофона"),
    ("Windows Security", "Безопасность Windows"),
    ("Find my device", "Поиск устройства"),
    ("For developers", "Для разработчиков"),
    ("Recovery", "Восстановление"),
    ("Activation", "Активация"),
    ("Troubleshoot", "Устранение неполадок"),
    ("Remote Desktop", "Удалённый рабочий стол"),
    ("Clipboard settings", "Параметры буфера обмена"),
    ("Nearby sharing", "Обмен с устройствами поблизости"),
    ("Region", "Регион"),
    ("Disks and volumes", "Диски и тома"),
    ("Control Panel", "Панель управления"),
    (
        "Manage devices and drivers",
        "Управление устройствами и драйверами",
    ),
    ("Events and logs of Windows", "События и журналы Windows"),
    (
        "Manage disks and partitions",
        "Управление дисками и разделами",
    ),
    ("Manage the computer", "Управление компьютером"),
    ("Network adapters", "Сетевые адаптеры"),
    (
        "Running programs and their load",
        "Запущенные программы и их нагрузка",
    ),
    ("Services", "Службы"),
    ("Registry Editor", "Редактор реестра"),
    ("System information", "Сведения о системе"),
    ("System configuration", "Конфигурация системы"),
    ("Task Scheduler", "Планировщик заданий"),
    ("Programs and Features", "Программы и компоненты"),
    ("User accounts", "Учётные записи пользователей"),
    ("Credential Manager", "Диспетчер учётных данных"),
    ("File Explorer options", "Параметры Проводника"),
    ("Environment variables", "Переменные среды"),
    (
        "Advanced system settings",
        "Дополнительные параметры системы",
    ),
    ("Windows Tools", "Инструменты Windows"),
    ("Windows Defender Firewall", "Брандмауэр Защитника Windows"),
    ("Resource Monitor", "Монитор ресурсов"),
    ("Character Map", "Таблица символов"),
    ("Lock the session", "Заблокировать сеанс"),
    (
        "Put the computer to sleep",
        "Перевести компьютер в спящий режим",
    ),
    ("Hibernate the computer", "Перевести компьютер в гибернацию"),
    ("Sign out of Windows", "Выйти из Windows"),
    ("Restart the computer", "Перезагрузить компьютер"),
    ("Shut down the computer", "Выключить компьютер"),
    ("Windows tool", "Средство Windows"),
    ("Length", "Длина"),
    ("Weight", "Масса"),
    ("Temperature", "Температура"),
    ("Capacity", "Объём"),
    ("Area", "Площадь"),
    ("Speed", "Скорость"),
    ("Data size", "Объём данных"),
    ("Duration", "Длительность"),
    // The dialog to shut down (winx-hotkeys).
    (
        "What should the computer do?",
        "Что должен сделать компьютер?",
    ),
    ("Switch user", "Сменить пользователя"),
    (
        "Shows the sign-in screen and keeps this session with its apps open.",
        "Показывает экран входа; этот сеанс и его приложения остаются открытыми.",
    ),
    ("Sign out", "Выйти из системы"),
    (
        "Closes all apps and ends the session.",
        "Закрывает все приложения и завершает сеанс.",
    ),
    ("Sleep", "Спящий режим"),
    (
        "Keeps the session in memory and puts the computer into a low-power state.",
        "Сохраняет сеанс в памяти и переводит компьютер в режим пониженного энергопотребления.",
    ),
    ("Hibernate", "Гибернация"),
    (
        "Saves the session to the disk and turns the computer off.",
        "Сохраняет сеанс на диск и выключает компьютер.",
    ),
    ("Update and shut down", "Обновить и завершить работу"),
    (
        "Installs the updates that wait, then turns the computer off.",
        "Устанавливает ожидающие обновления, затем выключает компьютер.",
    ),
    ("Shut down", "Завершение работы"),
    (
        "Closes all apps and turns the computer off.",
        "Закрывает все приложения и выключает компьютер.",
    ),
    ("Update and restart", "Обновить и перезагрузить"),
    (
        "Installs the updates that wait, then starts the computer again.",
        "Устанавливает ожидающие обновления, затем перезапускает компьютер.",
    ),
    ("Restart", "Перезагрузка"),
    (
        "Closes all apps, turns the computer off and starts it again.",
        "Закрывает все приложения, выключает компьютер и снова включает его.",
    ),
    ("OK", "ОК"),
    // How the displays show the desktop (winx-hotkeys).
    ("Project", "Проецирование"),
    ("PC screen only", "Только экран компьютера"),
    ("Duplicate", "Повторяющийся"),
    ("Extend", "Расширить"),
    ("Second screen only", "Только второй экран"),
    (
        "Connect to a wireless display",
        "Подключиться к беспроводному дисплею",
    ),
    (
        "Only one display is connected.",
        "Подключён только один дисплей.",
    ),
    // The keyboard layouts (winx-hotkeys).
    ("No window is typed into.", "Нет окна, в котором идёт ввод."),
    // The menu of Win+X (winx-hotkeys).
    ("Mobility Center", "Центр мобильности"),
    ("Power Options", "Управление электропитанием"),
    ("Event Viewer", "Просмотр событий"),
    ("System", "Система"),
    ("Device Manager", "Диспетчер устройств"),
    ("Network Connections", "Сетевые подключения"),
    ("Disk Management", "Управление дисками"),
    ("Computer Management", "Управление компьютером"),
    ("Terminal", "Терминал"),
    ("Terminal (Admin)", "Терминал (администратор)"),
    ("Windows PowerShell", "Windows PowerShell"),
    (
        "Windows PowerShell (Admin)",
        "Windows PowerShell (администратор)",
    ),
    ("Task Manager", "Диспетчер задач"),
    ("File Explorer", "Проводник"),
    ("Search", "Поиск"),
    ("Run", "Выполнить"),
    (
        "Shut down or sign out",
        "Завершение работы или выход из системы",
    ),
    // Settings: the button of the menu of Win+X (winx-hotkeys).
    ("Win+X menu", "Меню Win+X"),
    // Window snapping, rules, hot corners and the window menu.
    (
        "Choose a window for this space",
        "Выберите окно для этого места",
    ),
    ("Keep above other windows", "Держать поверх других окон"),
    (
        "Stop keeping above other windows",
        "Не держать поверх других окон",
    ),
    ("Window opacity", "Непрозрачность окна"),
    ("Move to the next display", "Переместить на следующий экран"),
    ("Snap to the left half", "Прикрепить к левой половине"),
    ("Snap to the right half", "Прикрепить к правой половине"),
    ("Restore the size of the window", "Восстановить размер окна"),
    ("Maximize the window", "Развернуть окно"),
    ("Minimize the window", "Свернуть окно"),
    ("Close the window", "Закрыть окно"),
    (
        "Create a rule for this window",
        "Создать правило для этого окна",
    ),
    ("Move to workspace", "Перенести на рабочий стол"),
    // Notifications: history, do not disturb and the bell.
    ("For 1 hour", "На 1 час"),
    ("Until morning", "До утра"),
    ("Until turned off", "Пока не выключено"),
    ("On until", "Включено до"),
    ("As scheduled, until", "По расписанию, до"),
    (
        "While an app fills the screen",
        "Пока приложение на весь экран",
    ),
    ("While a game runs", "Пока идёт игра"),
    ("While presenting", "Во время презентации"),
    ("While a display is duplicated", "Пока экран дублируется"),
    ("Unknown application", "Неизвестное приложение"),
    ("Banners are switched off", "Баннеры выключены"),
    // The history of the clipboard.
    ("Search the clipboard", "Поиск в буфере обмена"),
    ("Nothing was copied yet", "Ещё ничего не скопировано"),
    ("Clipboard history is off", "Журнал буфера обмена выключен"),
    ("Picture", "Изображение"),
    ("Pinned", "Закреплено"),
    // The quick settings: radios, hotspot, power mode and night light.
    ("On", "Вкл."),
    ("Unavailable", "Недоступно"),
    ("Bluetooth", "Bluetooth"),
    ("Airplane mode", "Авиарежим"),
    ("Mobile network", "Мобильная сеть"),
    ("FM radio", "FM-радио"),
    ("Radio", "Радиомодуль"),
    (
        "The radios cannot be read",
        "Не удаётся прочитать радиомодули",
    ),
    ("This machine has no radio", "В компьютере нет радиомодулей"),
    (
        "Switched off on the machine itself",
        "Выключен на самом компьютере",
    ),
    ("Mobile hotspot", "Хот-спот"),
    ("Devices", "Устройства"),
    ("Switching…", "Переключение…"),
    ("Any band", "Любой диапазон"),
    ("Network name", "Имя сети"),
    ("Devices on it", "Подключено устройств"),
    (
        "Scan with a phone to join",
        "Отсканируйте телефоном, чтобы подключиться",
    ),
    ("Mobile hotspot settings", "Параметры мобильного хот-спота"),
    (
        "There is no internet connection to share",
        "Нет подключения к интернету, которым можно поделиться",
    ),
    (
        "Windows does not say what the hotspot is",
        "Windows не сообщает состояние хот-спота",
    ),
    (
        "A group policy forbids the hotspot",
        "Групповая политика запрещает хот-спот",
    ),
    (
        "The Wi-Fi adapter cannot be a hotspot",
        "Адаптер Wi-Fi не может быть хот-спотом",
    ),
    (
        "The mobile operator forbids the hotspot",
        "Мобильный оператор запрещает хот-спот",
    ),
    (
        "This edition of Windows has no hotspot",
        "В этом выпуске Windows нет хот-спота",
    ),
    (
        "The application of the mobile operator is missing",
        "Не установлено приложение мобильного оператора",
    ),
    (
        "Windows does not allow the hotspot",
        "Windows не разрешает хот-спот",
    ),
    ("The hotspot is not available", "Хот-спот недоступен"),
    ("Power mode", "Режим питания"),
    ("Best power efficiency", "Максимальная экономия энергии"),
    ("Balanced", "Сбалансированный"),
    ("Best performance", "Максимальная производительность"),
    ("Efficiency", "Экономия"),
    ("Performance", "Производительность"),
    ("Set by the power plan", "Задаётся схемой питания"),
    (
        "This version of Windows has no power modes",
        "В этой версии Windows нет режимов питания",
    ),
    (
        "The power plan in use is not Balanced, so Windows offers no power mode",
        "Используется не сбалансированная схема питания, поэтому Windows не предлагает режимов",
    ),
    ("Battery saver is on", "Экономия заряда включена"),
    ("until", "до"),
    ("Night light settings", "Параметры ночного света"),
    (
        "Windows switches it by the schedule of its settings",
        "Windows включает его по расписанию из своих параметров",
    ),
    (
        "Tessera's own; no schedule",
        "Собственный ночной свет Tessera; без расписания",
    ),
    (
        "Tessera's own, from sunset to sunrise",
        "Собственный ночной свет Tessera, от заката до рассвета",
    ),
    (
        "Tessera's own; the schedule needs the place",
        "Собственный ночной свет Tessera; для расписания нужно указать место",
    ),
    (
        "Tessera's own, by the hours",
        "Собственный ночной свет Tessera, по часам",
    ),
    (
        "Windows holds no warmth of night light yet; set it once in its settings",
        "Windows ещё не хранит теплоту ночного света; задайте её один раз в параметрах",
    ),
    (
        "Windows keeps no state of night light yet; open it once in the settings",
        "Windows ещё не хранит состояние ночного света; откройте его один раз в параметрах",
    ),
    (
        "Windows keeps the state of night light in a way Tessera does not know",
        "Windows хранит состояние ночного света в незнакомом Tessera виде",
    ),
    // Quick settings: the power plans.
    (
        "Windows tells of no power plan",
        "Windows не сообщает ни одной схемы питания",
    ),
    // Quick settings: microphones, media sessions and flyouts.
    ("Input", "Ввод"),
    ("Sound settings", "Параметры звука"),
    ("Spatial sound", "Пространственный звук"),
    ("Microphone off", "Микрофон выключен"),
    ("Microphone on", "Микрофон включён"),
    ("Caps Lock on", "Caps Lock включён"),
    ("Caps Lock off", "Caps Lock выключен"),
    ("Num Lock on", "Num Lock включён"),
    ("Num Lock off", "Num Lock выключен"),
    ("Nothing is playing", "Ничего не воспроизводится"),
    ("Unnamed", "Без названия"),
    // Wallpaper: the widget and the theme of its colors.
    ("Wallpaper", "Обои"),
    ("Wallpaper colors", "Цвета обоев"),
    // Removable devices, the privacy indicator and battery warnings.
    ("Removable devices", "Съёмные устройства"),
    ("Eject", "Извлечь"),
    ("Ejecting…", "Извлечение…"),
    ("Safely remove", "Безопасное извлечение"),
    ("Nothing to take out", "Извлекать нечего"),
    ("Safe to remove", "Можно извлечь"),
    ("can now be taken out.", "теперь можно извлечь."),
    ("The device was not ejected", "Устройство не извлечено"),
    (
        "A program is using it; close its files and try again.",
        "Его использует программа; закройте её файлы и попробуйте снова.",
    ),
    ("It is in use by", "Его использует"),
    (
        "This account may not eject it.",
        "Этой учётной записи нельзя его извлечь.",
    ),
    (
        "Windows refused to eject it.",
        "Windows отказалась его извлечь.",
    ),
    ("A drive was plugged in", "Подключён диск"),
    ("A disc or a card was put in", "Вставлен диск или карта"),
    ("of the charge is left.", "заряда осталось."),
    ("The battery is low", "Батарея разряжается"),
    (
        "Plug the computer in soon.",
        "Скоро подключите компьютер к сети.",
    ),
    ("The battery is very low", "Батарея почти разряжена"),
    (
        "Plug the computer in now.",
        "Подключите компьютер к сети сейчас.",
    ),
    (
        "Plug the computer in now; it will soon go to sleep.",
        "Подключите компьютер к сети сейчас; скоро он перейдёт в спящий режим.",
    ),
    (
        "Plug the computer in now; it will soon hibernate.",
        "Подключите компьютер к сети сейчас; скоро он перейдёт в режим гибернации.",
    ),
    (
        "Plug the computer in now; it will soon shut down.",
        "Подключите компьютер к сети сейчас; скоро он выключится.",
    ),
    ("The battery is nearly empty", "Батарея почти пуста"),
    (
        "Save your work and plug the computer in.",
        "Сохраните работу и подключите компьютер к сети.",
    ),
    ("Microphone", "Микрофон"),
    ("Camera", "Камера"),
    ("Location", "Местоположение"),
    (
        "No application uses the microphone, the camera or the location",
        "Микрофон, камеру и местоположение не использует ни одно приложение",
    ),
    // The window switcher: its styles and filters.
    ("Workspace", "Рабочий стол"),
    ("Icon tiles", "Плитки значков"),
    ("Large pictures", "Большие изображения"),
    ("Compact list", "Компактный список"),
    ("Row of icons", "Ряд значков"),
    ("Which windows", "Какие окна"),
    ("This workspace", "Этот рабочий стол"),
    ("This display", "Этот дисплей"),
    ("All workspaces", "Все рабочие столы"),
    ("Minimized windows", "Свёрнутые окна"),
    ("In their place", "На своём месте"),
    ("After the others", "После остальных"),
    ("Left out", "Не показывать"),
    // integration: the verbs of the Shell in the menu of the file manager.
    ("New", "Новый"),
    ("Open with", "Открыть с помощью"),
    ("Choose another app", "Выбрать другое приложение"),
    ("Send to", "Отправить"),
    ("Show more options", "Показать дополнительные параметры"),
    // Shared by wave 2.
    ("Run as administrator", "Запуск от имени администратора"),
    ("Undo", "Отменить"),
    ("Redo", "Повторить"),
    ("Wallpaper settings", "Настройки обоев"),
    ("Display settings", "Параметры экрана"),
    ("Power settings", "Параметры питания"),
    ("Add widget", "Добавить виджет"),
    ("Add widgets", "Добавить виджеты"),
    ("Share", "Поделиться"),
    ("End task", "Снять задачу"),
    ("Kill process", "Завершить процесс"),
    ("Media", "Медиа"),
    ("Personalize", "Персонализация"),
    // declared-settings: settings of extensions and themes, layers of themes.
    ("Accent color", "Акцентный цвет"),
    ("Accent variant", "Вариант акцента"),
    ("Add a layer", "Добавить слой"),
    ("Island", "Остров"),
    ("Side dock", "Док сбоку"),
    ("Another theme", "Другая тема"),
    ("As Windows", "Как в Windows"),
    ("Bar", "Панель"),
    ("Browse", "Обзор"),
    ("Comfortable", "Просторно"),
    ("Compact", "Компактно"),
    ("Corner roundness", "Скругление углов"),
    ("Dark", "Тёмная"),
    ("Density", "Плотность"),
    (
        "Derives every color from another seed; the theme's own colors are replaced.",
        "Выводит все цвета из другого исходного; собственные цвета темы заменяются.",
    ),
    ("Dock size", "Размер панели задач"),
    (
        "Every color is derived from it.",
        "Из него выводятся все цвета.",
    ),
    ("Flat bars", "Плоские панели"),
    ("Font", "Шрифт"),
    ("Height of the bar fields", "Высота полей панели"),
    ("Installed extensions", "Установленные расширения"),
    ("Layers", "Слои"),
    ("Light", "Светлая"),
    (
        "Multiplies the height of the dock, its buttons and their icons.",
        "Умножает высоту панели задач, её кнопок и их значков.",
    ),
    ("No extension is installed.", "Расширения не установлены."),
    (
        "Nothing is stacked over the theme.",
        "Поверх темы ничего не наложено.",
    ),
    ("Reset all", "Сбросить всё"),
    ("Scheme", "Схема"),
    (
        "Some settings are declared wrongly and are left out:",
        "Некоторые настройки объявлены неверно и пропущены:",
    ),
    (
        "The installed fonts are being read.",
        "Читаются установленные шрифты.",
    ),
    (
        "The widgets of a bar stand on the wallpaper without fields behind them.",
        "Виджеты панели стоят на обоях без полей за ними.",
    ),
    (
        "Themes stacked over the theme, in order: each changes only what it sets, and the last one wins.",
        "Темы, наложенные поверх темы по порядку: каждая меняет только то, что задаёт, и побеждает последняя.",
    ),
    (
        "This theme declares no settings.",
        "Эта тема не объявляет настроек.",
    ),
    ("Value", "Значение"),
    // Wave 2, extension-api: what an extension asks to be allowed.
    ("know what media is playing", "знать, что играет"),
    (
        "play, pause and skip media",
        "запускать, приостанавливать и переключать медиа",
    ),
    (
        "read the processor, memory, battery and network meters",
        "читать показания процессора, памяти, батареи и сети",
    ),
    ("know the network connection", "знать сетевое подключение"),
    ("list the open windows", "видеть список открытых окон"),
    (
        "bring windows in front, minimize, close and move them",
        "выводить окна на передний план, сворачивать, закрывать и перемещать их",
    ),
    ("know the workspaces", "знать рабочие пространства"),
    ("read the colors of the theme", "читать цвета темы"),
    (
        "open its popups by itself",
        "самому открывать свои всплывающие окна",
    ),
    ("post notices", "публиковать уведомления"),
    ("do the actions", "выполнять действия"),
    // Wave 2, resources-icon-packs.
    (
        "Allow, install and add to the bar",
        "Разрешить, установить и добавить на панель",
    ),
    (
        "Allow, install and add to the dock",
        "Разрешить, установить и добавить в док",
    ),
    ("Icon packs", "Наборы значков"),
    ("Application icons", "Значки приложений"),
    ("Find an application", "Найти приложение"),
    ("Choose an icon", "Выбрать значок"),
    ("Its own icon", "Вернуть свой значок"),
    ("Show more", "Показать ещё"),
    (
        "The picture could not be used. It can be a PNG, JPEG or ICO file.",
        "Картинка не подошла. Нужен файл PNG, JPEG или ICO.",
    ),
    ("Wallpapers", "Обои"),
    ("Tiling layouts", "Раскладки тайлинга"),
    (
        "The registries offer no icon packs",
        "Реестры не предлагают наборов значков",
    ),
    (
        "The registries offer no wallpapers",
        "Реестры не предлагают обоев",
    ),
    (
        "The registries offer no tiling layouts",
        "Реестры не предлагают раскладок тайлинга",
    ),
    (
        "An icon pack changes the pictures of icons and nothing else.",
        "Набор значков меняет только изображения значков.",
    ),
    (
        "A wallpaper is a picture and changes nothing else.",
        "Обои — это картинка, и больше они ничего не меняют.",
    ),
    (
        "A tiling layout says where windows go and nothing else.",
        "Раскладка тайлинга задаёт только расположение окон.",
    ),
    ("Deletes the icon pack.", "Удаляет набор значков."),
    ("Deletes the picture.", "Удаляет картинку."),
    ("Deletes the layout file.", "Удаляет файл раскладки."),
    ("Use", "Использовать"),
    ("Stop using", "Не использовать"),
    ("Apply", "Применить"),
    ("Its name for the tiling:", "Имя для тайлинга:"),
    ("Check for updates", "Проверить обновления"),
    ("Update all", "Обновить все"),
    ("Updates:", "Обновления:"),
    ("tessera:// links", "Ссылки tessera://"),
    ("Open in Tessera", "Открывать в Tessera"),
    ("Install from a link", "Установка по ссылке"),
    ("From the registry", "Из реестра"),
    (
        "This registry is not among those of the configuration. Install only what you trust.",
        "Этого реестра нет в конфигурации. Устанавливайте только то, чему доверяете.",
    ),
    ("No link was followed", "Ни одна ссылка не открыта"),
    ("Close", "Закрыть"),
    ("Installing…", "Установка…"),
    ("Removing…", "Удаление…"),
    // surfaces-edges: bars at any edge and the menu of a bar.
    ("Back", "Назад"),
    ("Left bar", "Левая панель"),
    ("Right bar", "Правая панель"),
    ("the other displays", "другие экраны"),
    ("the chosen displays", "выбранные экраны"),
    ("Move to the start", "В начало"),
    ("Move to the middle", "В центр"),
    ("Move to the end", "В конец"),
    ("Remove widget", "Удалить виджет"),
    ("Arrange widgets", "Расставить виджеты"),
    ("Edge", "Край"),
    ("Top edge", "Верхний край"),
    ("Bottom edge", "Нижний край"),
    ("Left edge", "Левый край"),
    ("Right edge", "Правый край"),
    ("Thickness", "Толщина"),
    ("Thin", "Тонкая"),
    ("Medium", "Средняя"),
    ("Thick", "Толстая"),
    ("Thicker", "Толще"),
    ("Thinner", "Тоньше"),
    ("Other displays", "Другие экраны"),
    ("Add bar", "Добавить панель"),
    ("Remove bar", "Удалить панель"),
    ("Remove this bar?", "Удалить эту панель?"),
    ("Alignment", "Выравнивание"),
    ("Chosen displays", "Выбранные экраны"),
    // Wave 2, workspaces-dynamic.
    ("Send window here", "Отправить окно сюда"),
    ("No icon", "Без значка"),
    // tiling-layouts: the layouts and the tiling widget.
    ("Floating", "Свободно"),
    ("BSP", "Двоичное деление"),
    ("Dwindle", "Спираль"),
    ("Ultrawide", "Сверхширокий"),
    ("Centered", "По центру"),
    ("Tall", "Высокая"),
    ("Wide", "Широкая"),
    ("Three columns", "Три столбца"),
    // integration of wave 2: the icon packs in the settings.
    (
        "The icon packs in use, in order: the first that has an icon for a program or a kind of file gives it.",
        "Используемые наборы значков по порядку: значок даёт первый набор, в котором он есть для программы или типа файлов.",
    ),
    ("No icon pack is in use.", "Наборы значков не используются."),
    ("Open the marketplace", "Открыть магазин"),
    ("Use an icon pack", "Использовать набор значков"),
    // integration of wave 2: the shortcuts of extensions in the settings.
    ("Shortcuts", "Сочетания клавиш"),
    ("no keys", "без клавиш"),
    (
        "Other keys are bound to these actions with a [[key]] in config.toml.",
        "Другие клавиши назначаются этим действиям записью [[key]] в config.toml.",
    ),
    // window-behaviour-rules: the window menu and the action kill-window.
    ("Keep below other windows", "Держать под другими окнами"),
    (
        "Stop keeping below other windows",
        "Не держать под другими окнами",
    ),
    ("Fill the display", "На весь экран"),
    ("Stop filling the display", "Выйти из полноэкранного режима"),
    ("Hide the title bar", "Скрыть заголовок окна"),
    ("Show the title bar", "Показать заголовок окна"),
    ("Move with the keyboard", "Переместить с клавиатуры"),
    ("Resize with the keyboard", "Изменить размер с клавиатуры"),
    ("Kill window", "Завершить окно"),
    (
        "Click a window to end its program. Esc cancels.",
        "Щёлкните окно, чтобы завершить его программу. Esc — отмена.",
    ),
    ("Process", "Процесс"),
    (
        "It ends at once: what it has not saved is lost.",
        "Она завершится сразу: всё несохранённое пропадёт.",
    ),
    // integration of wave 2: the window menu shows a window on all workspaces.
    ("On all workspaces", "На всех рабочих столах"),
    // taskview: Task View and Present Windows.
    ("Type to search", "Начните вводить для поиска"),
    ("No windows are open", "Нет открытых окон"),
    // dock-taskbar: the menu of a button of the dock.
    ("New window", "Новое окно"),
    ("Unpin", "Открепить"),
    ("Pin to the dock", "Закрепить на доке"),
    ("Keep in the Dock", "Оставить в Dock"),
    ("Options", "Параметры"),
    ("Close window", "Закрыть окно"),
    ("Close all windows", "Закрыть все окна"),
    ("Window menu", "Меню окна"),
    // Wave 2, jumplists-peek: the sections of a jump list.
    ("Frequent", "Часто используемые"),
    ("Recent", "Последние"),
    ("Tasks", "Задачи"),
    // tray-bluetooth: the notification area, Bluetooth and Wi-Fi.
    ("Show in bar", "Показать на панели"),
    ("Move to overflow", "Переместить в скрытые"),
    ("Show hidden icons", "Показать скрытые значки"),
    ("Available devices", "Доступные устройства"),
    ("Ready to pair", "Готово к сопряжению"),
    ("Pair", "Связать"),
    ("Pairing", "Сопряжение"),
    ("PIN", "PIN-код"),
    (
        "Type this PIN on the device:",
        "Введите этот PIN-код на устройстве:",
    ),
    (
        "Does the device show this PIN?",
        "Устройство показывает этот PIN-код?",
    ),
    ("Type the PIN of the device", "Введите PIN-код устройства"),
    (
        "The device refused the pairing",
        "Устройство отклонило сопряжение",
    ),
    (
        "The device did not answer in time",
        "Устройство не ответило вовремя",
    ),
    (
        "The device is not ready to pair; put it in pairing mode",
        "Устройство не готово к сопряжению; переведите его в режим сопряжения",
    ),
    ("The pairing was cancelled", "Сопряжение отменено"),
    ("The device was not paired", "Устройство не сопряжено"),
    (
        "Right-click again to remove it",
        "Щёлкните правой кнопкой ещё раз, чтобы удалить",
    ),
    (
        "Windows offers no way to connect this device from here; it connects by itself when it is switched on",
        "Windows не позволяет подключить это устройство отсюда; оно подключается само, когда включено",
    ),
    ("Disconnect", "Отключить"),
    ("Join a hidden network", "Подключиться к скрытой сети"),
    (
        "For a network that does not show its name",
        "Для сети, которая не показывает своё имя",
    ),
    ("WPA2-Personal", "WPA2-Personal"),
    ("WPA3-Personal", "WPA3-Personal"),
    ("Wi-Fi settings", "Параметры Wi-Fi"),
    (
        "WPA-Enterprise and WEP networks are joined in the Wi-Fi settings of Windows",
        "К сетям WPA-Enterprise и WEP подключаются в параметрах Wi-Fi Windows",
    ),
    (
        "The name of a network has 1 to 32 Latin characters",
        "Имя сети содержит от 1 до 32 латинских символов",
    ),
    // flyouts-input-clock.
    ("All day", "Весь день"),
    ("No events", "Нет событий"),
    // integration of wave 2: where flyouts appear, in the settings.
    ("Where flyouts appear", "Где появляются индикаторы"),
    ("Top", "Сверху"),
    ("Bottom", "Снизу"),
    ("Left side", "Слева"),
    ("Right side", "Справа"),
    // launcher-kickoff: the runners, the menu of the applications, the views and what is recommended.
    ("Calculations", "Вычисления"),
    ("Unit conversion", "Перевод единиц"),
    (
        "Conversions of units and currencies",
        "Перевод единиц и валют",
    ),
    ("Commands", "Команды"),
    (
        "Programs, paths and addresses to run",
        "Программы, пути и адреса для запуска",
    ),
    ("Web shortcuts", "Веб-сокращения"),
    (
        "Searches on the web by a keyword",
        "Поиск в интернете по ключевому слову",
    ),
    (
        "Open windows by their titles and programs",
        "Открытые окна по заголовкам и программам",
    ),
    ("Processes", "Процессы"),
    (
        "Ends the processes of a program",
        "Завершает процессы программы",
    ),
    (
        "Locking, sleep, signing out, restarting, shutting down",
        "Блокировка, сон, выход, перезагрузка, завершение работы",
    ),
    ("Settings pages", "Страницы параметров"),
    (
        "Pages of the Settings app and the Control Panel",
        "Страницы приложения «Параметры» и панели управления",
    ),
    ("Emoji", "Эмодзи"),
    (
        "Emoji and symbols to copy",
        "Эмодзи и символы для копирования",
    ),
    ("Recent documents", "Недавние документы"),
    ("The documents opened lately", "Недавно открытые документы"),
    ("Search the web", "Искать в интернете"),
    (
        "A search on the web for anything",
        "Поиск в интернете чего угодно",
    ),
    ("Bookmarks", "Закладки"),
    (
        "Bookmarks of Edge, Chrome, Brave, Vivaldi and Firefox",
        "Закладки Edge, Chrome, Brave, Vivaldi и Firefox",
    ),
    ("Spelling", "Орфография"),
    ("Checks the spelling of a word", "Проверяет написание слова"),
    ("Time zones", "Часовые пояса"),
    (
        "The time in another zone, and conversions between zones",
        "Время в другом поясе и пересчёт между поясами",
    ),
    ("Terminal profiles", "Профили терминала"),
    (
        "The profiles of Windows Terminal",
        "Профили Windows Terminal",
    ),
    ("Editor sessions", "Сеансы редактора"),
    (
        "Folders and workspaces opened in Visual Studio Code and VSCodium",
        "Папки и рабочие области, открытые в Visual Studio Code и VSCodium",
    ),
    ("Unicode characters", "Символы Юникода"),
    (
        "Characters by their code or name, to copy",
        "Символы по коду или имени для копирования",
    ),
    ("Help", "Справка"),
    (
        "What each runner answers",
        "На что отвечает каждый обработчик",
    ),
    (
        "What the installed extensions answer",
        "Что отвечают установленные расширения",
    ),
    ("A character without a name", "Символ без имени"),
    ("Local time", "Местное время"),
    (
        "Windows has no spell checker",
        "В Windows нет проверки орфографии",
    ),
    (
        "No dictionary for the languages of the user",
        "Нет словаря для языков пользователя",
    ),
    ("“{}” is spelled right", "«{}» написано правильно"),
    ("“{}” is not in the dictionary", "«{}» нет в словаре"),
    (
        "Open {} in Windows Terminal",
        "Открыть {} в Windows Terminal",
    ),
    ("Terminal profile", "Профиль терминала"),
    ("Open {} in {}", "Открыть {} в {}"),
    ("Pin to Start", "Закрепить на начальном экране"),
    ("Unpin from Start", "Открепить от начального экрана"),
    ("Unpin from the dock", "Открепить от дока"),
    ("Add to desktop", "Добавить на рабочий стол"),
    ("App settings", "Параметры приложения"),
    ("Uninstall", "Удалить"),
    ("Remove from list", "Удалить из списка"),
    ("Uninstalled", "Удалено"),
    ("Not uninstalled", "Не удалено"),
    ("Added to the desktop", "Добавлено на рабочий стол"),
    ("Not added to the desktop", "Не добавлено на рабочий стол"),
    ("Recently added", "Недавно добавлено"),
    (
        "The files you open and the applications you install show here",
        "Здесь появятся открываемые файлы и устанавливаемые приложения",
    ),
    ("Recommended", "Рекомендуем"),
    ("Not in a folder", "Вне папок"),
    ("Packaged apps", "Пакетные приложения"),
    (
        "Pin applications to Start to find them here",
        "Закрепите приложения на начальном экране, чтобы найти их здесь",
    ),
    ("All apps", "Все приложения"),
    ("Favorites", "Избранное"),
    ("Categories", "Категории"),
    // files-previews: thumbnails, the preview and details panes, columns of
    // the Shell, cloud states, the Recycle Bin and undo labels.
    ("Status", "Состояние"),
    ("Offline", "Нет сети"),
    ("no internet", "без интернета"),
    ("Network, sound and battery", "Сеть, звук и батарея"),
    ("Original location", "Исходное расположение"),
    ("Date deleted", "Дата удаления"),
    ("Title", "Название"),
    ("Authors", "Авторы"),
    ("Rating", "Оценка"),
    ("Tags", "Теги"),
    ("Comments", "Комментарии"),
    ("Dimensions", "Размеры"),
    ("Date taken", "Дата съемки"),
    ("Camera maker", "Изготовитель камеры"),
    ("Camera model", "Модель камеры"),
    ("Date created", "Дата создания"),
    ("Owner", "Владелец"),
    ("Attributes", "Атрибуты"),
    ("Available when online", "Доступно при подключении к сети"),
    (
        "Always available on this device",
        "Всегда доступно на этом устройстве",
    ),
    ("Available on this device", "Доступно на этом устройстве"),
    (
        "Restore the selected items",
        "Восстановить выделенные объекты",
    ),
    ("Delete permanently", "Удалить навсегда"),
    ("Undo copy", "Отменить копирование"),
    ("Undo move", "Отменить перемещение"),
    ("Undo rename", "Отменить переименование"),
    ("Undo delete", "Отменить удаление"),
    ("Undo new folder", "Отменить создание папки"),
    ("Undo new item", "Отменить создание объекта"),
    ("Undo restore", "Отменить восстановление"),
    ("Redo copy", "Повторить копирование"),
    ("Redo move", "Повторить перемещение"),
    ("Redo rename", "Повторить переименование"),
    ("Redo delete", "Повторить удаление"),
    ("Redo new folder", "Повторить создание папки"),
    ("Redo new item", "Повторить создание объекта"),
    ("Select a file to preview it", "Выберите файл для просмотра"),
    (
        "Only the beginning of the file is shown",
        "Показано только начало файла",
    ),
    (
        "There is no preview of this kind of file",
        "Для файлов этого типа нет просмотра",
    ),
    (
        "The preview handler did not answer",
        "Обработчик просмотра не ответил",
    ),
    ("The preview cannot be shown", "Просмотр невозможен"),
    (
        "Select an item to see its details",
        "Выберите объект, чтобы увидеть сведения о нем",
    ),
    ("Save", "Сохранить"),
    ("Preview pane", "Область просмотра"),
    ("Details pane", "Область сведений"),
    // files-compat.
    (
        "No drive is waiting for a choice.",
        "Нет диска, ожидающего выбора.",
    ),
    (
        "Choose what to do with this drive.",
        "Выберите, что делать с этим диском.",
    ),
    (
        "Choose what happens with this drive.",
        "Выберите, что происходит с этим диском.",
    ),
    ("Choose what to do", "Выбрать действие"),
    (
        "Folders and drives opened by other programs come here; virtual folders such as Control Panel stay with Explorer.",
        "Папки и диски, которые открывают другие программы, открываются здесь; виртуальные папки, такие как панель управления, остаются за Проводником.",
    ),
    ("Folders open as before", "Папки открываются как раньше"),
    (
        "Folders open in Tessera Files",
        "Папки открываются в Tessera Files",
    ),
    ("Folders were not changed", "Открытие папок не изменено"),
    (
        "Other programs open folders as they did before Tessera Files took them.",
        "Другие программы открывают папки так же, как до Tessera Files.",
    ),
    (
        "Tessera Files could not open the folder, and Explorer gave it back. Start Tessera and try again, or run `tessera files revert` to have Explorer open folders.",
        "Tessera Files не смог открыть папку, и Проводник вернул её обратно. Запустите Tessera и повторите попытку или выполните `tessera files revert`, чтобы папки открывал Проводник.",
    ),
    ("Tessera Files", "Tessera Files"),
    (
        "The choice is kept for drives of this kind; Settings > AutoPlay changes it.",
        "Выбор сохраняется для дисков этого типа; изменить его можно в Параметрах > Автозапуск.",
    ),
    // Integration: the network entries of This PC in the file manager.
    ("Map network drive", "Подключить сетевой диск"),
    ("Disconnect network drive", "Отключить сетевой диск"),
    ("Add a network location", "Добавить сетевое расположение"),
    // desktop-icons: the menus of the desktop.
    ("View", "Вид"),
    ("Sort by", "Сортировка"),
    ("Paste shortcut", "Вставить ярлык"),
    ("Create shortcut", "Создать ярлык"),
    ("Small icons", "Мелкие значки"),
    ("Medium icons", "Обычные значки"),
    ("Auto arrange icons", "Упорядочить значки автоматически"),
    ("Align icons to grid", "Выровнять значки по сетке"),
    ("Show desktop icons", "Отображать значки рабочего стола"),
    ("Arrange cards", "Расставить карточки"),
    ("Next wallpaper", "Следующие обои"),
    // wallpaper-looks: the wallpaper settings.
    ("Own pictures", "Свои изображения"),
    (
        "Add a folder as a collection",
        "Добавить папку как коллекцию",
    ),
    ("As on all displays", "Как на всех экранах"),
    ("Display {}", "Экран {}"),
    ("Source", "Источник"),
    ("Collections", "Коллекции"),
    ("Fit", "Заполнение"),
    ("Position", "Положение"),
    ("Adjustments", "Коррекция"),
    ("Flip", "Отражение"),
    ("Overlay", "Наложение"),
    (
        "Videos are mirrored, placed and overlaid; blur, brightness, contrast and saturation are not applied to them.",
        "Видео отражаются, размещаются и накрываются цветом; размытие, яркость, контраст и насыщенность к ним не применяются.",
    ),
    ("Change every", "Менять каждые"),
    ("Blur", "Размытие"),
    ("Saturation", "Насыщенность"),
    ("Strength", "Сила"),
    ("Pause when covered", "Пауза под окнами"),
    ("Shuffle", "Вперемешку"),
    ("Pictures and videos", "Изображения и видео"),
    ("Wallpaper of Windows", "Обои Windows"),
    ("Picture of the day", "Изображение дня"),
    ("Color", "Цвет"),
    ("Cover", "Заполнить"),
    ("Contain", "Вписать"),
    ("Stretch", "Растянуть"),
    ("Tile", "Замостить"),
    ("Span", "Расширить"),
    ("None", "Нет"),
    ("Horizontal", "По горизонтали"),
    ("Vertical", "По вертикали"),
    ("Both", "Оба"),
    ("Normal", "Обычный"),
    ("Multiply", "Умножение"),
    ("Screen", "Экран"),
    ("Darken", "Затемнение"),
    ("Lighten", "Осветление"),
    ("Soft light", "Мягкий свет"),
    // system-settings: displays, power, performance mode.
    (
        "At least one display has to stay on.",
        "Хотя бы один экран должен оставаться включённым.",
    ),
    ("Block sleep", "Без сна"),
    (
        "Block sleep and screen locking",
        "Запретить сон и блокировку экрана",
    ),
    (
        "Keeps the screen on and the computer awake until switched off or Tessera closes.",
        "Экран не гаснет и компьютер не засыпает, пока это не выключено или Tessera не закрыта.",
    ),
    (
        "Drag the displays to arrange them; a click chooses one.",
        "Перетаскивайте экраны, чтобы расставить их; щелчок выбирает экран.",
    ),
    ("In force: {}", "Действует: {}"),
    ("Keep changes", "Сохранить изменения"),
    (
        "Keep these display settings?",
        "Сохранить эти параметры экрана?",
    ),
    (
        "Keep these display settings? The old ones come back in {} seconds.",
        "Сохранить эти параметры экрана? Прежние вернутся через {} с.",
    ),
    (
        "The old ones come back in {} seconds.",
        "Прежние вернутся через {} с.",
    ),
    ("Main display", "Основной дисплей"),
    ("Make this the main display", "Сделать основным дисплеем"),
    ("Never", "Никогда"),
    ("Orientation", "Ориентация"),
    ("Performance mode", "Режим производительности"),
    ("Refresh rate", "Частота обновления"),
    ("Resolution", "Разрешение"),
    ("Revert", "Вернуть"),
    ("Scale", "Масштаб"),
    (
        "Shows the same as display {}",
        "Показывает то же, что экран {}",
    ),
    (
        "The displays cannot be read: {}",
        "Не удаётся прочитать экраны: {}",
    ),
    ("{} h", "{} ч"),
    ("{} min", "{} мин"),
    ("{}% (recommended)", "{}% (рекомендуется)"),
    ("Do nothing", "Ничего не делать"),
    ("Minimal", "Минимальный"),
    ("Extreme", "Предельный"),
    ("Landscape", "Альбомная"),
    ("Portrait", "Книжная"),
    ("Landscape (flipped)", "Альбомная (перевёрнутая)"),
    ("Portrait (flipped)", "Книжная (перевёрнутая)"),
    ("Plugged in", "От сети"),
    ("On battery", "От батареи"),
    ("Turn off the screen after", "Отключать экран через"),
    (
        "Put the computer to sleep after",
        "Переводить компьютер в сон через",
    ),
    ("Turn off the display", "Отключить дисплей"),
    ("When I close the lid", "При закрытии крышки"),
    (
        "When I press the power button",
        "При нажатии кнопки питания",
    ),
    ("When I press the sleep button", "При нажатии кнопки сна"),
    ("Automatic", "Автоматически"),
    (
        "Windows chooses the mode and the place of a display that is switched on; they can be changed once it is on.",
        "Режим и место включаемого экрана выбирает Windows; их можно изменить, когда он включится.",
    ),
    (
        "Windows gives no power plan in use, so its settings cannot be shown",
        "Windows не сообщает текущую схему электропитания, поэтому её параметры не показать",
    ),
    (
        "Windows has no setting for a battery charge limit; where the battery has one, the maker's own app sets it.",
        "В Windows нет настройки предела заряда батареи; где он есть, его задаёт приложение производителя.",
    ),
    ("Explorer", "Проводник"),
    ("Click to pin:", "Нажмите, чтобы закрепить:"),
    ("Open with Win+E", "Открывать по Win+E"),
    (
        "Folders of other programs open here",
        "Папки из других программ открываются здесь",
    ),
    (
        "It is in the Start menu and the search as well, and a widget of a bar opens it.",
        "Файлы Tessera есть и в меню «Пуск», и в поиске; ещё их открывает виджет панели.",
    ),
    ("Folders", "Папки"),
    ("Group by", "Группировать"),
    ("Date", "Дата"),
    ("Folders first", "Сначала папки"),
    (
        "Remember the view of each folder",
        "Помнить вид каждой папки",
    ),
    ("Reopen the last tabs", "Открывать последние вкладки"),
    ("Main page", "Главная"),
    ("Often used", "Часто используемые"),
    ("Two columns", "Две колонки"),
    ("Full screen", "Во весь экран"),
    ("Search only", "Только поиск"),
    (
        "Replaces the bars, the Start menu and the popups; pinned applications stay.",
        "Заменяет панели, меню «Пуск» и всплывающие окна; закреплённые приложения остаются.",
    ),
    ("Good morning", "Доброе утро"),
    ("Good afternoon", "Добрый день"),
    ("Good evening", "Добрый вечер"),
    ("Good night", "Доброй ночи"),
    ("Large clock", "Большие часы"),
    ("Clock with hands", "Часы со стрелками"),
    ("Greeting", "Приветствие"),
    ("Meters as rings", "Кольца нагрузки"),
    ("Ready-made desktops", "Готовые рабочие столы"),
    (
        "Sets the arrangement, the Start menu, the cards and the theme at once; pinned applications and the wallpaper stay.",
        "Меняет сразу расположение панелей, меню «Пуск», карточки и тему; закреплённые приложения и обои остаются.",
    ),
    ("Widgets on the desktop", "Виджеты на рабочем столе"),
    (
        "Replaces the cards of the desktop.",
        "Заменяет карточки рабочего стола.",
    ),
    ("My day", "Мой день"),
    ("Overview", "Обзор"),
    ("Neon", "Неон"),
    ("Control room", "Пульт"),
    ("Quiet", "Тишина"),
    ("On a panel", "На подложке"),
    ("Disk", "Диск"),
    ("Check automatically", "Проверять автоматически"),
    ("Install automatically", "Устанавливать автоматически"),
    ("Offer previews", "Предлагать предварительные версии"),
    ("Check now", "Проверить сейчас"),
    ("Restart now", "Перезапустить"),
    ("Try again", "Попробовать снова"),
    ("What is new", "Что нового"),
    ("Open the page", "Открыть страницу"),
    ("Not checked yet", "Ещё не проверялось"),
    ("Checking for updates", "Проверка обновлений"),
    ("This is the newest version", "Установлена последняя версия"),
    (
        "The releases could not be read",
        "Не удалось проверить обновления",
    ),
    ("A newer version is out", "Доступна новая версия"),
    ("Downloading", "Загрузка"),
    (
        "Installed, used after a restart",
        "Установлено, заработает после перезапуска",
    ),
    ("The update was not installed", "Обновление не установлено"),
    ("Tessera can be updated", "Вышло обновление Tessera"),
    (
        "Tessera could not update itself",
        "Tessera не смогла обновиться",
    ),
    (
        "The update is used once Tessera starts again",
        "Обновление заработает после перезапуска",
    ),
    ("Restart to update", "Перезапустить для обновления"),
    (
        "Start Tessera with Windows",
        "Запускать Tessera вместе с Windows",
    ),
    // The notch, the cat, the cards of a day and of decoration, the menu
    // bar, the Control Center, the search and their settings.
    ("day", "день"),
    ("days", "дней"),
    ("days (2 to 4)", "дня"),
    ("Bento", "Бенто"),
    ("Studio", "Студия"),
    ("Board", "Доска"),
    ("Mood board", "Мудборд"),
    (
        "Multiplies the radii of the corners; fully round ones stay round.",
        "Умножает радиусы углов; полностью круглые остаются круглыми.",
    ),
    ("Dusk", "Сумерки"),
    ("Both sides", "По бокам"),
    ("Morning", "Утро"),
    ("Application", "Приложение"),
    ("Apps", "Приложения"),
    ("Book", "Книга"),
    ("Clock of dots", "Часы из точек"),
    ("Control Center", "Пункт управления"),
    ("Countdown", "Обратный отсчёт"),
    ("Habits", "Привычки"),
    ("Line of the day", "Фраза дня"),
    ("Menu bar", "Строка меню"),
    ("Moon", "Луна"),
    ("Notes", "Заметки"),
    ("Photos", "Фотографии"),
    ("Planner", "Планировщик"),
    ("Timer", "Таймер"),
    ("Water", "Вода"),
    ("Widgets one by one", "Виджеты по одному"),
    (
        "A click lays a widget where there is room, or takes it off.",
        "Щелчок кладёт виджет на свободное место или убирает его.",
    ),
    ("Microphone is muted", "Микрофон выключен"),
    ("Mute the microphone", "Выключить микрофон"),
    ("Mute the sound", "Выключить звук"),
    (
        "No application uses the microphone",
        "Микрофоном никто не пользуется",
    ),
    ("Sound is muted", "Звук выключен"),
    ("Dark mode", "Тёмный режим"),
    ("Page", "Страница"),
    ("Pages", "Страницы"),
    ("Reading", "Чтение"),
    (
        "Write down the book you read",
        "Запишите книгу, которую читаете",
    ),
    ("Choose a day to count down to", "Выберите день для отсчёта"),
    ("A new habit", "Новая привычка"),
    ("A new note", "Новая заметка"),
    ("Cups of water a day", "Стаканов воды в день"),
    ("What you wait for", "Чего вы ждёте"),
    (
        "Write how many pages it has",
        "Запишите, сколько в ней страниц",
    ),
    (
        "Write the day as 2027-02-14",
        "Запишите день как 2027-02-14",
    ),
    ("YYYY-MM-DD", "ГГГГ-ММ-ДД"),
    ("This week", "Эта неделя"),
    ("Write down a habit to keep", "Запишите привычку"),
    ("Nothing is noted", "Заметок нет"),
    ("What is to be done", "Что нужно сделать"),
    ("Add a task for today", "Добавить задачу на сегодня"),
    ("Nothing is planned for today", "На сегодня ничего нет"),
    ("Cups of water today", "Стаканов воды сегодня"),
    (
        "There are no pictures in the folder of this card",
        "В папке этой карточки нет картинок",
    ),
    (
        "Ask the question you keep avoiding.",
        "Задайте вопрос, который откладываете.",
    ),
    (
        "Begin with the smallest part.",
        "Начните с самой малой части.",
    ),
    (
        "Done today beats perfect someday.",
        "Сделано сегодня лучше, чем идеально когда-нибудь.",
    ),
    (
        "Drink some water, then decide.",
        "Выпейте воды, потом решайте.",
    ),
    (
        "Keep what helps and let the rest go.",
        "Оставьте то, что помогает, остальное отпустите.",
    ),
    (
        "Leave room for a good surprise.",
        "Оставьте место хорошему сюрпризу.",
    ),
    (
        "Look out of the window for a minute.",
        "Посмотрите минуту в окно.",
    ),
    (
        "One thing at a time, all the way.",
        "По одному делу за раз, и до конца.",
    ),
    ("Rest is part of the work.", "Отдых — часть работы."),
    (
        "Say thank you to someone today.",
        "Скажите сегодня кому-нибудь спасибо.",
    ),
    ("Slow is still moving.", "Медленно — тоже вперёд."),
    (
        "Tidy one corner and see what follows.",
        "Приберите один угол и посмотрите, что будет.",
    ),
    ("First quarter", "Первая четверть"),
    ("Full in", "Полнолуние через"),
    ("Full moon", "Полнолуние"),
    ("Full within a day", "Полнолуние в течение суток"),
    ("Last quarter", "Последняя четверть"),
    ("New moon", "Новолуние"),
    ("Waning crescent", "Убывающий серп"),
    ("Waning gibbous", "Убывающая луна"),
    ("Waxing crescent", "Растущий серп"),
    ("Waxing gibbous", "Растущая луна"),
    ("Everything", "Всё"),
    ("Lyrics", "Текст песни"),
    ("Actual size", "Исходный размер"),
    ("Edit", "Правка"),
    ("Find…", "Найти…"),
    ("Go", "Переход"),
    ("macOS Dark", "macOS, тёмная"),
    ("Help of the program", "Справка программы"),
    ("Open…", "Открыть…"),
    ("Print…", "Печать…"),
    ("Save as…", "Сохранить как…"),
    ("Tessera on GitHub", "Tessera на GitHub"),
    ("Window", "Окно"),
    ("Zoom in", "Увеличить"),
    ("Zoom out", "Уменьшить"),
    ("Hide", "Скрыть"),
    ("Hide the others", "Скрыть остальные"),
    ("Show all windows", "Показать все окна"),
    ("About this PC", "Об этом компьютере"),
    ("Lock", "Заблокировать"),
    ("Restart or shut down…", "Перезагрузить или выключить…"),
    ("Tessera settings", "Настройки Tessera"),
    ("Windows settings", "Параметры Windows"),
    ("A little", "Немного"),
    ("Clearly", "Заметно"),
    ("A lot", "Сильно"),
    ("At the end of the dock", "В конце дока"),
    ("Bars that move with the sound", "Столбики под звук"),
    ("Black", "Чёрный"),
    ("Cat", "Котик"),
    ("Cat that walks on the dock", "Котик гуляет по доку"),
    ("At its left", "Слева"),
    ("At its right", "Справа"),
    ("Button held down", "Удержание кнопки"),
    ("Buttons of the notch", "Кнопки острова"),
    ("Charging", "Зарядка"),
    ("Click", "Щелчок"),
    ("Double click", "Двойной щелчок"),
    ("Gestures of the notch", "Жесты"),
    (
        "Island or notch at the top of the display",
        "Остров или чёлка вверху экрана",
    ),
    ("Middle button", "Средняя кнопка"),
    ("Next track", "Следующий трек"),
    ("Assistant", "Ассистент"),
    ("Ask the assistant", "Спросить ассистента"),
    ("Ask something", "Спросите что-нибудь"),
    (
        "Paste the key and press Enter",
        "Вставьте ключ и нажмите Enter",
    ),
    (
        "Ask about anything, or have it play music, set a timer or open a program.",
        "Спросите о чём угодно или попросите включить музыку, поставить таймер, открыть программу.",
    ),
    ("The assistant answers with", "Ассистент отвечает через"),
    (
        "It needs a key of your account there, which Windows keeps encrypted. Your questions go to that service.",
        "Нужен ключ вашего аккаунта там; Windows хранит его зашифрованным. Ваши вопросы уходят в этот сервис.",
    ),
    ("Listening…", "Слушаю…"),
    ("Thinking…", "Думаю…"),
    (
        "The assistant needs a key first",
        "Сначала дайте ассистенту ключ",
    ),
    ("The key was not accepted", "Ключ не принят"),
    (
        "Name a model in [assistant] of the configuration",
        "Укажите модель в [assistant] файла конфигурации",
    ),
    (
        "The limit of the account is reached",
        "Лимит аккаунта исчерпан",
    ),
    ("The model cannot be reached", "Модель недоступна"),
    ("The model declined to answer", "Модель отказалась отвечать"),
    ("The answer broke off", "Ответ оборвался"),
    ("The model did not answer", "Модель не ответила"),
    (
        "Switch on online speech recognition in the settings of Windows",
        "Включите распознавание голоса в сети в параметрах Windows",
    ),
    (
        "There is no microphone, or Windows keeps it from programs",
        "Микрофона нет, или Windows не даёт его программам",
    ),
    (
        "Windows has no speech recognition for this language",
        "В Windows нет распознавания речи для этого языка",
    ),
    ("Nothing was heard", "Ничего не слышно"),
    (
        "Speech recognition did not work",
        "Распознать речь не удалось",
    ),
    ("Answers come from", "Отвечает"),
    ("Ollama, on this computer", "Ollama, на этом компьютере"),
    ("Model", "Модель"),
    ("Haiku, the quickest", "Haiku, самая быстрая"),
    ("Answers read out", "Озвучивать ответы"),
    ("After a spoken question", "После вопроса голосом"),
    (
        "It may open programs and switch things",
        "Может открывать программы и менять настройки",
    ),
    ("Always", "Всегда"),
    ("Notch or island", "Чёлка или остров"),
    ("Only by an action", "Только по действию"),
    ("Open the panel", "Открыть панель"),
    ("Play or pause", "Пуск или пауза"),
    ("Player and buttons", "Плеер и кнопки"),
    ("Processor and memory", "Процессор и память"),
    ("Right button", "Правая кнопка"),
    ("Shape", "Форма"),
    ("Show the player", "Показать плеер"),
    (
        "Show volume and other changes in it",
        "Показывать в нём громкость и другие изменения",
    ),
    ("Time", "Время"),
    ("Timer for 5 minutes", "Таймер на 5 минут"),
    ("Title of what plays", "Название трека"),
    ("Under the pointer", "Под указателем"),
    ("Color of the cover", "Цвет обложки"),
    ("Downloads and Recycle Bin", "Загрузки и корзина"),
    ("Filters by kind", "Фильтры по типу"),
    ("Fur", "Шёрстка"),
    ("Ginger", "Рыжий"),
    ("Gray", "Серый"),
    ("White", "Белый"),
    (
        "Icons grow under the pointer",
        "Значки растут под указателем",
    ),
    (
        "Icons jump while a program starts",
        "Значки прыгают при запуске",
    ),
    (
        "Lyrics (asked of lrclib.net)",
        "Текст песни (с сайта lrclib.net)",
    ),
    ("Motion and folders", "Движение и папки"),
    ("Notch", "Чёлка"),
    ("Nothing", "Ничего"),
    ("Preview of what is chosen", "Просмотр выбранного"),
    ("Search field", "Строка поиска"),
    ("Search in the Start menu", "Поиск в меню «Пуск»"),
    ("Stays where it is", "Сидит на месте"),
    ("Tabs of the notch", "Вкладки острова"),
    ("Every tab is switched off", "Все вкладки выключены"),
    ("Time is up", "Время вышло"),
    ("Pause", "Пауза"),
    ("Resume", "Продолжить"),
    ("Stop", "Стоп"),
    ("Open the folder", "Открыть папку"),
    ("Call", "Звонок"),
    ("Clipboard", "Буфер обмена"),
    ("Show the desktop", "Показать рабочий стол"),
    ("Project to a second screen", "Вывести на второй экран"),
    ("Screenshot", "Снимок экрана"),
    ("Looks", "Образы"),
    ("Random", "Случайный"),
    ("New look", "Новый образ"),
    ("Day", "День"),
    ("Actions", "Действия"),
    ("Record the screen", "Записать экран"),
    ("Feed the cat", "Покормить кота"),
    ("Pick a color", "Взять цвет с экрана"),
    ("Color picker", "Пипетка"),
    ("Copied", "Скопировано"),
    ("Ends at", "Закончится в"),
    ("Most of the processor", "Больше всего занимают процессор"),
    ("Most of the memory", "Больше всего занимают память"),
    (
        "Steam has no games on this computer",
        "На этом компьютере нет игр Steam",
    ),
    ("Spin", "Крутить"),
    ("Play", "Играть"),
    ("Not played yet", "Ещё не запускалась"),
    ("Played today", "Вы играли сегодня"),
    ("Days since you played it", "Дней без неё"),
    (
        "Name a calendar file or feed to see its events here",
        "Укажите файл или ленту календаря, и события появятся здесь",
    ),
    (
        "Eyes while nothing goes on",
        "Глаза, когда ничего не происходит",
    ),
    (
        "Picture beside it while a timer runs",
        "Обложка рядом, пока идёт таймер",
    ),
    ("Clock of glowing tubes", "Ламповые часы"),
    ("Record that plays", "Пластинка"),
    ("Games of Steam", "Игры Steam"),
    ("What to play tonight", "Во что поиграть вечером"),
    ("Programs that take the most", "Самые прожорливые программы"),
    ("The day by the hour", "День по часам"),
    ("Games", "Игры"),
    ("Day of the week", "День недели"),
    ("Game night", "Игровой вечер"),
    ("Aurora", "Сияние"),
    ("Forest", "Лес"),
    ("Ocean", "Океан"),
    ("Sunset", "Закат"),
    ("Glacier", "Ледник"),
    ("Rosewood", "Палисандр"),
    ("Lilac", "Сирень"),
    ("Ember", "Угли"),
    ("Graphite", "Графит"),
    ("Matcha", "Матча"),
    ("Midnight", "Полночь"),
    ("Mocha", "Мокко"),
    ("Nebula", "Туманность"),
    ("Sakura", "Сакура"),
    ("Synthwave", "Синтвейв"),
    ("Fjord", "Фьорд"),
    ("Coral", "Коралл"),
    (
        "%H hour, %I hour of 12, %M minute, %S second, %A day, %d date, %B month",
        "%H час, %I час из 12, %M минута, %S секунда, %A день недели, %d число, %B месяц",
    ),
    ("* stands for any letters", "* заменяет любые буквы"),
    ("A button each", "По кнопке на каждое"),
    ("A button in the corner", "Кнопка в углу"),
    ("A character of the icon font", "Символ шрифта значков"),
    (
        "A character of the icon font for each",
        "По символу шрифта значков на каждый",
    ),
    (
        "A character of the icon font, or tessera",
        "Символ шрифта значков или tessera",
    ),
    (
        "A click goes to the next one",
        "Щелчок переключает на следующий",
    ),
    ("A click opens", "Щелчок открывает"),
    ("A color", "Цвет"),
    (
        "A hidden bar comes when a window calls",
        "Скрытый бар выходит, когда окно зовёт",
    ),
    ("A new icon goes", "Новый значок попадает"),
    ("A new look by itself", "Новый образ сам по себе"),
    ("A tile dropped on another", "Плитка, брошенная на другую"),
    ("A window of its own", "Своё окно"),
    ("Above the others", "Поверх остальных"),
    ("Across the displays", "Сквозь все экраны"),
    ("Actions of Tessera", "Действия Tessera"),
    ("Address of the server", "Адрес сервера"),
    (
        "All but a few while the list is empty",
        "Почти все, пока список пуст",
    ),
    (
        "All of them while the list is empty",
        "Все, пока список пуст",
    ),
    ("Alt+P shows and hides it", "Alt+P показывает и прячет его"),
    (
        "Alt+Shift+P shows and hides it",
        "Alt+Shift+P показывает и прячет его",
    ),
    (
        "An action by its name and what it is given, as tessera do takes them. An empty one does nothing.",
        "Имя действия и то, что ему передаётся, как в tessera do. Пустое ничего не делает.",
    ),
    ("And over the others", "И поверх остальных"),
    ("Another track", "Другой трек"),
    ("Another workspace", "Другой рабочий стол"),
    ("Any action for a gesture", "Любое действие на жест"),
    ("Anywhere", "Где угодно"),
    ("As for all meters", "Как у всех датчиков"),
    ("As in Windows", "Как в Windows"),
    ("As it comes", "Как задумано"),
    ("As it is", "Как есть"),
    (
        "As it opens, where the last one was",
        "При открытии, где было прошлое",
    ),
    ("As it was", "Как было"),
    ("As large as it is", "В своём размере"),
    ("As loud as it is", "Как есть по громкости"),
    ("As on the others", "Как на остальных"),
    ("As the theme says", "Как в теме"),
    ("As the window opens", "При открытии окна"),
    ("As they opened", "Как открылись"),
    ("As wide as the gap", "Шириной с отступ"),
    ("At its sides", "По бокам"),
    ("At set hours", "По часам"),
    ("At the end", "В конце"),
    ("At the left", "Слева"),
    ("At the right", "Справа"),
    ("At the start", "В начале"),
    ("At the widget", "У виджета"),
    ("AutoPlay for drives", "Автозапуск дисков"),
    ("Background turns solid", "Фон становится сплошным"),
    ("Banners at once", "Баннеров сразу"),
    ("Battery of Bluetooth devices", "Заряд устройств Bluetooth"),
    ("Begins with", "Начинается с"),
    ("Behind the arrow", "За стрелку"),
    ("Below the others", "Под остальными"),
    ("Blocks", "Блоки"),
    ("Border of Windows", "Рамка Windows"),
    ("Browsers", "Браузеры"),
    ("Button that adds one", "Кнопка добавления"),
    ("Buttons and fields", "Кнопки и поля"),
    ("Buttons, in this order", "Кнопки в этом порядке"),
    ("By itself", "Сама"),
    ("By name", "По имени"),
    ("Calendar and launcher", "Календарь и поиск программ"),
    ("Calendars", "Календари"),
    ("Caps Lock and Num Lock", "Caps Lock и Num Lock"),
    ("Cards on a panel", "Карточки на панели"),
    ("Changes places with it", "Меняется с ней местами"),
    ("Characters", "Символы"),
    ("Class of the window", "Класс окна"),
    ("Closes it", "Закрывает его"),
    ("Closes the window", "Закрывает окно"),
    ("Code to scan", "Код для сканирования"),
    ("Collection shown", "Показанная подборка"),
    ("Color behind", "Цвет позади"),
    ("Color of the eyes", "Цвет глаз"),
    ("Color of the light", "Цвет свечения"),
    ("Color over the wallpaper", "Цвет поверх обоев"),
    ("Colors, beside the wallpaper", "Цвета, кроме обоев"),
    ("Colors: damping", "Цвета: затухание"),
    ("Colors: speed", "Цвета: скорость"),
    ("Columns of the actions", "Столбцов у действий"),
    ("Columns of the overview", "Столбцов на главной"),
    ("Comes from", "Откуда берётся"),
    (
        "Components of Active Setup first",
        "Сначала компоненты Active Setup",
    ),
    ("Copies a color as", "Копирует цвет как"),
    ("Corner", "Угол"),
    ("Corners and distances", "Углы и расстояния"),
    ("Corners and edges", "Углы и края"),
    ("Corners at the handle", "Углы у ползунка"),
    ("Corners of panels", "Углы панелей"),
    ("Corners of the bar fields", "Углы полей бара"),
    ("Count of the notifications", "Число уведомлений"),
    ("Count of the windows", "Число окон"),
    ("Counted in the dock", "Счётчик в доке"),
    ("Counts", "Считает"),
    (
        "Ctrl+Win+Alt+E opens Task Manager and Explorer, Ctrl+Win+Alt+R starts Tessera again",
        "Ctrl+Win+Alt+E открывает диспетчер задач и проводник, Ctrl+Win+Alt+R перезапускает Tessera",
    ),
    ("Dark from and to", "Темно с и до"),
    ("Days it begins on", "Дни, в которые начинается"),
    ("Desktop icons", "Значки рабочего стола"),
    ("Development", "Разработка"),
    ("Dialogs of Windows", "Диалоги Windows"),
    ("Display, counted from the left", "Экран, считая слева"),
    (
        "Distance between menu lines",
        "Расстояние между строками меню",
    ),
    ("Distance from a corner", "Расстояние от угла"),
    ("Distance from an edge", "Расстояние от края"),
    ("Distance from the edge", "Расстояние до края"),
    ("Distance from the side", "Расстояние сбоку"),
    (
        "Distance from the top or the bottom",
        "Расстояние сверху или снизу",
    ),
    ("Distance from the window", "Расстояние от окна"),
    (
        "Distance of the background from the edges",
        "Расстояние фона от краёв",
    ),
    (
        "Distance of the island from the edge",
        "Расстояние островка от края",
    ),
    ("Dividers", "Разделители"),
    ("Do not disturb by itself", "Не беспокоить по расписанию"),
    ("Done by", "Чем делается"),
    ("Dots", "Точки"),
    ("Downloads, trash", "Загрузки, корзина"),
    ("Drive", "Диск"),
    (
        "Edges draw a moved window within",
        "Края притягивают окно с",
    ),
    ("Ends with", "Кончается на"),
    ("Enlargement", "Увеличение"),
    ("Errors", "Ошибки"),
    (
        "Even while do not disturb is on",
        "Даже в режиме «Не беспокоить»",
    ),
    (
        "Every day while the list is empty",
        "Каждый день, пока список пуст",
    ),
    ("Every display", "Каждый экран"),
    ("Every display has its own", "У каждого экрана свои"),
    ("Every program as a list", "Все программы списком"),
    ("Every program as tiles", "Все программы плитками"),
    ("Everything moves", "Двигается всё"),
    (
        "Explorer starts as Tessera quits",
        "Проводник запускается при выходе из Tessera",
    ),
    ("Eyes and picture", "Глаза и обложка"),
    ("Fewest", "Наименьшее число"),
    ("Fields behind the widgets", "Поля под виджетами"),
    ("File of the program", "Файл программы"),
    ("Files and Explorer", "Файлы и проводник"),
    (
        "Files or addresses of iCalendar",
        "Файлы или адреса iCalendar",
    ),
    ("Files show what they hold", "Файлы показывают содержимое"),
    ("Folders at the end", "Папки в конце"),
    ("Folders searched", "Папки для поиска"),
    ("Folders show what they hold", "Папки показывают содержимое"),
    (
        "Follow the folder options of Explorer",
        "Следовать параметрам папок проводника",
    ),
    (
        "For a server of your own that speaks as the chosen one does",
        "Для своего сервера, который отвечает так же, как выбранный",
    ),
    (
        "For kinds of files Tessera does not show itself, such as PDF",
        "Для файлов, которые Tessera не показывает сама, например PDF",
    ),
    ("Format of the date", "Формат даты"),
    ("Format of the time", "Формат времени"),
    ("Friday", "Пятница"),
    ("From", "С"),
    ("From sunset to sunrise", "От заката до рассвета"),
    ("Full at", "Полная при"),
    ("Fully round corners", "Полностью круглые углы"),
    ("Gap after the wave", "Промежуток после волны"),
    ("Gap around the handle", "Промежуток у ползунка"),
    ("Gradient from and to", "Градиент от и до"),
    ("Has in it", "Содержит"),
    ("Height of a menu line", "Высота строки меню"),
    ("Height of a result", "Высота результата"),
    ("Height of an hour", "Высота часа"),
    ("Height of the handle", "Высота ползунка"),
    ("Height of the search field", "Высота поля поиска"),
    ("Height of the wave", "Высота волны"),
    ("Hides", "Прячется"),
    ("Hours between two looks", "Часов между проверками"),
    ("Hours shown", "Показано часов"),
    ("Hours to 12", "12-часовой формат"),
    ("Hours without banners", "Часы без баннеров"),
    ("How names are compared", "Как сравниваются имена"),
    ("How workspaces behave", "Как ведут себя рабочие столы"),
    ("Icon and name", "Значок и имя"),
    ("Icon of the Start button", "Значок кнопки «Пуск»"),
    ("Icon of the dock", "Значок дока"),
    ("Icons are shown", "Значки показаны"),
    ("Icons of the tray", "Значки трея"),
    ("Icons, in order", "Значки по порядку"),
    ("In a game", "В игре"),
    ("In a random order", "В случайном порядке"),
    ("In order", "По порядку"),
    ("In place of Explorer", "Вместо проводника"),
    ("In shares of the display", "В долях экрана"),
    (
        "In shares of the work area; a window dragged with Shift snaps there",
        "В долях рабочей области; окно, перетащенное с Shift, встаёт туда",
    ),
    ("In the bar", "В баре"),
    ("In the desktop of Windows", "В рабочем столе Windows"),
    ("In the middle", "По центру"),
    ("In the middle of the bar", "По центру бара"),
    ("In the middle of the display", "По центру экрана"),
    ("Into the bar", "В бар"),
    ("It does not change", "Не меняется"),
    ("Items kept", "Хранится записей"),
    (
        "Its colors then follow the picture under it",
        "Тогда его цвета следуют картинке под ним",
    ),
    ("Its memory", "Его память"),
    (
        "Its notifications are shown",
        "Его уведомления показываются",
    ),
    (
        "Its number from the left, or its name",
        "Его номер слева или имя",
    ),
    (
        "Its top left corner in shares of the work area",
        "Его левый верхний угол в долях рабочей области",
    ),
    ("Keep pictures", "Хранить картинки"),
    ("Keep what is copied", "Хранить скопированное"),
    (
        "Key that moves a window by any place",
        "Клавиша, с которой окно тянется за любое место",
    ),
    (
        "Keys for when something hangs",
        "Клавиши на случай зависания",
    ),
    (
        "Keys of the volume and of media",
        "Клавиши громкости и плеера",
    ),
    ("Kind of window", "Вид окна"),
    ("Laid on", "Наложен"),
    ("Large", "Большая"),
    ("Largest picture", "Наибольшая картинка"),
    ("Largest size", "Наибольший размер"),
    ("Largest width", "Наибольшая ширина"),
    ("Latitude", "Широта"),
    (
        "Layouts at the maximize button",
        "Раскладки у кнопки «Развернуть»",
    ),
    ("Layouts of your own", "Свои раскладки"),
    ("Least distance", "Наименьшее расстояние"),
    ("Left out of the tiles", "Не в плитке"),
    ("Left to right", "Слева направо"),
    ("Left, top, width, height", "Слева, сверху, ширина, высота"),
    ("Length of the mark", "Длина метки"),
    ("Length of the mark in front", "Длина метки активной"),
    ("Length of the ruler", "Длина линейки"),
    ("Length of the wave", "Длина волны"),
    ("Level line", "Линия уровня"),
    ("Line to write a task in", "Строка для новой задачи"),
    ("Lines", "Строки"),
    ("Lists", "Списки"),
    ("Little moves", "Двигается мало"),
    ("Load", "Нагрузка"),
    ("Longest wait for a preview", "Сколько ждать миниатюру"),
    ("Longitude", "Долгота"),
    ("Look", "Вид"),
    ("Look of the wallpaper", "Вид обоев"),
    ("Looks that go round", "Образы, которые чередуются"),
    ("Loudness of each", "Громкость каждого"),
    ("Main color", "Главный цвет"),
    (
        "Make it the wallpaper of Windows too",
        "Ставить и обоями Windows",
    ),
    (
        "Marks of OneDrive, Git and others",
        "Метки OneDrive, Git и других",
    ),
    ("Maximized", "Развёрнуто"),
    ("Medium corners", "Средние углы"),
    ("Medium distance", "Среднее расстояние"),
    ("Menus of the program in front", "Меню активной программы"),
    ("Meter", "Шкала"),
    ("Meters", "Датчики"),
    ("Microphone muted", "Микрофон выключен"),
    ("Middle", "Середина"),
    (
        "Middle button on a title bar",
        "Средняя кнопка на заголовке",
    ),
    ("Minimized", "Свёрнуто"),
    ("Minimizes it", "Сворачивает его"),
    (
        "Minutes there is a button for",
        "Минуты, для которых есть кнопка",
    ),
    ("Mixed", "Смешивание"),
    ("Model and server", "Модель и сервер"),
    ("More videos", "Другие видео"),
    ("Most", "Наибольшее число"),
    ("Motion", "Движение"),
    ("Motion and power", "Движение и питание"),
    ("Mouse and windows", "Мышь и окна"),
    ("Name beside the picture", "Имя рядом с картинкой"),
    ("Name of the plan", "Название схемы"),
    ("Name of the program", "Имя программы"),
    ("Names and icons", "Имена и значки"),
    ("Names beside the icons", "Имена рядом со значками"),
    ("Names, in order", "Имена по порядку"),
    ("Near the top of the display", "Ближе к верху экрана"),
    ("Never of these classes", "Никогда этих классов"),
    ("Never these programs", "Никогда эти программы"),
    ("Never with these titles", "Никогда с такими заголовками"),
    ("New programs", "Новые программы"),
    ("No", "Нет"),
    ("No Start button", "Без кнопки «Пуск»"),
    ("None, the widgets stand alone", "Нет, виджеты стоят сами"),
    ("Not given", "Не задано"),
    ("Not in the dock", "Не в доке"),
    ("Not in the window switcher", "Не в переключателе окон"),
    ("Not these games", "Кроме этих игр"),
    ("Nothing moves", "Ничего не двигается"),
    ("Notices", "Сообщения"),
    ("Notifications kept", "Хранится уведомлений"),
    ("Numbers of the weeks", "Номера недель"),
    ("Of every display", "Всех экранов"),
    ("Of the workspace shown", "Показанного рабочего стола"),
    ("Of this display", "Этого экрана"),
    (
        "Offer windows for the rest of the display",
        "Предлагать окна на остаток экрана",
    ),
    (
        "Offers to update while updates wait",
        "Предлагает обновиться, когда есть обновления",
    ),
    ("On a grid", "По сетке"),
    ("On every workspace", "На каждом рабочем столе"),
    ("On mains power", "От сети"),
    ("One button", "Одна кнопка"),
    (
        "One button that opens them",
        "Одна кнопка, которая их открывает",
    ),
    ("One display", "Один экран"),
    (
        "One of your own is typed as name=action, such as Terminal=open wt.exe",
        "Своя пишется как имя=действие, например Terminal=open wt.exe",
    ),
    ("One workspace", "Один рабочий стол"),
    ("Only in place of Explorer", "Только вместо проводника"),
    ("Only minimized ones", "Только свёрнутые"),
    ("Only these programs", "Только эти программы"),
    ("Opacity", "Непрозрачность"),
    ("Opacity of panels", "Непрозрачность панелей"),
    (
        "Opacity while another is in front",
        "Непрозрачность, пока активно другое",
    ),
    ("Opens another window", "Открывает ещё одно окно"),
    ("Or a popup it opens", "Или окно, которое он открывает"),
    (
        "Or a program and its arguments",
        "Или программа и её аргументы",
    ),
    (
        "Other programs draw previews",
        "Другие программы рисуют миниатюры",
    ),
    ("Other time zones", "Другие часовые пояса"),
    ("Out of the top edge", "Из верхнего края"),
    ("Outlines", "Контуры"),
    ("Over the whole display", "На весь экран"),
    ("Panel behind the widgets", "Панель под виджетами"),
    ("Panels", "Панели"),
    ("Panels, bars and menus", "Панели, бары и меню"),
    ("Panels: damping", "Панели: затухание"),
    ("Panels: speed", "Панели: скорость"),
    ("Password managers", "Менеджеры паролей"),
    ("Path of the program", "Путь к программе"),
    ("Picker of colors", "Взятие цвета"),
    ("Picture beside it", "Обложка рядом"),
    ("Picture in picture", "Картинка в картинке"),
    ("Picture of the day from", "Картинка дня из"),
    (
        "Pictures and folders of pictures",
        "Картинки и папки с ними",
    ),
    ("Pictures of files", "Миниатюры файлов"),
    (
        "Pictures while Windows is dark",
        "Картинки, пока Windows тёмная",
    ),
    (
        "Pictures while Windows is light",
        "Картинки, пока Windows светлая",
    ),
    ("Pill", "Капсула"),
    ("Pills", "Капсулы"),
    ("Pinned and recent", "Закреплённые и недавние"),
    ("Pinned as tiles", "Закреплённые плитками"),
    ("Pinned first", "Сначала закреплённые"),
    ("Pinned programs", "Закреплённые программы"),
    ("Place and size", "Место и размер"),
    ("Place of their window", "Место их окна"),
    ("Places and drives at the side", "Папки и диски сбоку"),
    ("Popup it opens", "Какое окно открывает"),
    ("Power", "Питание"),
    ("Program and its arguments", "Программа и её аргументы"),
    ("Programs", "Программы"),
    ("Programs of the Store too", "И программы из Store"),
    ("Puts it below the others", "Убирает его под остальные"),
    ("Random order", "Случайный порядок"),
    (
        "Rates of currencies, asked of the European Central Bank",
        "Курсы валют от Европейского центрального банка",
    ),
    ("Ready-made rules", "Готовые правила"),
    (
        "Recent files before anything is typed",
        "Недавние файлы до набора",
    ),
    ("Regular expression", "Регулярное выражение"),
    ("Repository", "Репозиторий"),
    (
        "Rest at the edge before it comes",
        "Задержка у края до появления",
    ),
    ("Rest on it first", "Сначала задержаться на нём"),
    ("Rest on the button first", "Сначала задержаться на кнопке"),
    ("Rest there first", "Сначала задержаться там"),
    ("Rings, from the outside", "Кольца, начиная с внешнего"),
    ("Room and dragging", "Отступы и перетаскивание"),
    (
        "Room around snapped windows",
        "Отступ вокруг пристыкованных окон",
    ),
    ("Room around the tiles", "Отступ вокруг плиток"),
    ("Room at the edges of the display", "Отступ у краёв экрана"),
    ("Room for the value", "Место под значение"),
    ("Round button", "Круглая кнопка"),
    ("Row", "Строка"),
    ("Rules for programs", "Правила для программ"),
    ("Rules for windows", "Правила для окон"),
    ("Saturday", "Суббота"),
    ("Second accent", "Второй акцент"),
    ("Secondary text", "Второстепенный текст"),
    ("Seconds", "Секунды"),
    (
        "Seen from the southern half of the earth",
        "Вид из южного полушария",
    ),
    ("Seen on every one", "Видны на каждом"),
    ("Sessions", "Сеансы"),
    ("Sets in use", "Включённые наборы"),
    ("Settings of Windows", "Параметры Windows"),
    ("Share of the edge it takes", "Какую часть края занимает"),
    ("Show all of it", "Показать целиком"),
    ("Shown", "Показывается"),
    ("Shows before anything is typed", "Показывает до набора"),
    ("Size of a button", "Размер кнопки"),
    ("Size of a day", "Размер дня"),
    ("Size of the icons", "Размер значков"),
    ("Size of the text", "Размер текста"),
    ("Size of the tiles", "Размер плиток"),
    ("Sliders", "Ползунки"),
    ("Small", "Малая"),
    ("Small corners", "Малые углы"),
    ("Small distance", "Малое расстояние"),
    ("Small things: damping", "Мелочи: затухание"),
    ("Small things: speed", "Мелочи: скорость"),
    ("Smaller buttons", "Кнопки поменьше"),
    ("Smallest size", "Наименьший размер"),
    ("Snapping", "Прилипание"),
    ("Something fills the display", "Что-то на весь экран"),
    ("Sound of videos", "Звук видео"),
    ("Speed of videos", "Скорость видео"),
    ("Stands on the wallpaper", "Стоит на обоях"),
    ("Start button opens", "Кнопка «Пуск» открывает"),
    (
        "Start the programs of the session",
        "Запускать программы сеанса",
    ),
    ("Startup in place of Explorer", "Запуск вместо проводника"),
    ("State", "Состояние"),
    (
        "Step of the keys that resize",
        "Шаг клавиш, меняющих размер",
    ),
    ("Step of the wheel", "Шаг колеса"),
    ("Tabs", "Вкладки"),
    ("Tabs, in this order", "Вкладки в этом порядке"),
    ("Takes its place in the row", "Встаёт на её место в ряду"),
    ("Takes the room there is", "Занимает всё свободное место"),
    ("Tessera draws the icons", "Значки рисует Tessera"),
    ("Text and icons", "Текст и значки"),
    ("Text of the empty field", "Текст пустого поля"),
    ("Text on the main color", "Текст на главном цвете"),
    ("The battery runs low", "Батарея садится"),
    (
        "The last one leads to the first",
        "За последним идёт первый",
    ),
    ("The lower, the warmer", "Чем меньше, тем теплее"),
    ("The name of a collection", "Имя подборки"),
    (
        "The page Wallpaper, which the menu of the desktop opens, shows the pictures themselves.",
        "Сами картинки показывает страница «Обои», которую открывает меню рабочего стола.",
    ),
    ("The same", "Так же"),
    (
        "The second helps where the icons are not seen",
        "Второе помогает, если значков не видно",
    ),
    ("The user beside it", "Рядом пользователь"),
    (
        "The usual one of who answers",
        "Обычная для того, кто отвечает",
    ),
    (
        "The window under the pointer comes in front",
        "Окно под указателем становится активным",
    ),
    (
        "The word of a web shortcut: g, ddg, bing, ya, wiki, gh, yt",
        "Слово веб-ярлыка: g, ddg, bing, ya, wiki, gh, yt",
    ),
    ("Thickness of the mark", "Толщина метки"),
    ("Thursday", "Четверг"),
    ("Tiled", "В плитке"),
    ("Tiles of the actions", "Плитки действий"),
    ("Tiles, in this order", "Плитки в этом порядке"),
    ("Time a picture stays", "Сколько держится картинка"),
    ("Time and dates", "Время и даты"),
    ("Time before it goes", "Сколько держится до ухода"),
    ("Time between readings", "Время между замерами"),
    ("Time between runs", "Время между запусками"),
    ("Time it stays", "Сколько держится"),
    ("Time of a turn", "Время оборота"),
    ("Title of the window", "Заголовок окна"),
    ("Top to bottom", "Сверху вниз"),
    ("Tuesday", "Вторник"),
    ("Two fingers to the left", "Два пальца влево"),
    ("Two fingers to the right", "Два пальца вправо"),
    (
        "Two times of day; without them, it is dark while Windows is",
        "Два времени суток; без них темно тогда же, когда в Windows",
    ),
    ("Under a maximized window", "Под развёрнутым окном"),
    ("Units and currencies", "Единицы и валюты"),
    ("Until", "До"),
    ("Until it is opened", "Пока не откроют"),
    ("Video", "Видео"),
    ("Videos stand still on battery", "От батареи видео стоят"),
    (
        "Videos stand still once windows cover",
        "Видео стоят, когда окна закрывают",
    ),
    ("Volume of videos", "Громкость видео"),
    ("Wait before them", "Ждать перед ними"),
    ("Wallpaper of one display", "Обои одного экрана"),
    ("Wallpaper of one workspace", "Обои одного рабочего стола"),
    ("Warmth", "Теплота"),
    (
        "Way between pinned and all",
        "Переход между закреплёнными и всеми",
    ),
    ("Web", "Интернет"),
    ("Wednesday", "Среда"),
    (
        "What a flyout shows",
        "Что показывает всплывающая подсказка",
    ),
    ("What a look changes", "Что меняет образ"),
    ("What is chosen", "Выбранное"),
    ("What is free", "Сколько свободно"),
    ("What is given below", "Что задано ниже"),
    ("What the action is given", "Что передаётся действию"),
    (
        "What widgets and actions open it by",
        "По чему его открывают виджеты и действия",
    ),
    ("Wheel down", "Колесо вниз"),
    ("Wheel goes through the windows", "Колесо листает окна"),
    ("Wheel up", "Колесо вверх"),
    ("When", "Когда"),
    ("Whenever it changes", "При каждом изменении"),
    ("Where", "Где"),
    ("Where a shorter one stands", "Где стоит более короткий"),
    ("Where it goes", "Куда попадает"),
    ("Where it opens", "Где открывается"),
    ("Where the web is searched", "Где искать в интернете"),
    ("Where updates come from", "Откуда берутся обновления"),
    ("Which part is seen", "Какая часть видна"),
    ("Which windows are tiled", "Какие окна в плитке"),
    ("Which windows belong to one", "Какие окна к чему относятся"),
    ("While a window lies over it", "Пока над ним окно"),
    ("While energy saver is on", "При экономии заряда"),
    ("While it flashes", "Пока мигает"),
    ("While the display is duplicated", "Пока экран дублируется"),
    ("While the pointer is elsewhere", "Пока указатель не на нём"),
    ("While windows snap", "Пока окна прилипают"),
    ("Who answers", "Кто отвечает"),
    ("Whoever can", "Кто может"),
    ("Widgets without fields", "Виджеты без полей"),
    (
        "Width and height in shares of the work area",
        "Ширина и высота в долях рабочей области",
    ),
    ("Width of the handle", "Ширина ползунка"),
    ("Width of the title", "Ширина заголовка"),
    ("Window of files", "Окно файлов"),
    ("Windows it is for", "Для каких окон"),
    ("Windows let float", "Свободные окна"),
    ("Windows of one program", "Окна одной программы"),
    ("Windows shown", "Какие окна показаны"),
    ("Windows snap at the edges", "Окна прилипают к краям"),
    (
        "With nothing at either side, it shows the time",
        "Если по бокам ничего нет, показывает время",
    ),
    (
        "With two more digits for how much of it is laid on, as #00000060",
        "Ещё две цифры задают, сколько его наложено: #00000060",
    ),
    ("Without a second line", "Без второй строки"),
    ("Without a title bar", "Без заголовка"),
    (
        "Words of the song, asked of lrclib.net",
        "Текст песни, берётся с lrclib.net",
    ),
    ("Yes", "Да"),
    ("Zones of your own", "Свои зоны"),
    (
        "Zones, each left, top, width, height",
        "Зоны: слева, сверху, ширина, высота",
    ),
    (
        "all, primary, others, a number from the left, or the name of a display",
        "all, primary, others, номер слева или имя экрана",
    ),
    ("center, or 0.25 0.1", "center или 0.25 0.1"),
    ("Colors, sizes and motion", "Цвета, размеры и движение"),
    (
        "What is set here holds over every theme and every look.",
        "Заданное здесь действует поверх любой темы и любого образа.",
    ),
    ("Flyouts and notices", "Индикаторы и сообщения"),
    ("More options", "Ещё настройки"),
    ("New popup", "Новое окно"),
    ("Popups", "Всплывающие окна"),
    ("More popups", "Другие окна"),
    ("Remove the popup", "Убрать окно"),
    ("Second column", "Второй столбец"),
    (
        "Popups that come with Tessera. A click on one puts it into your layout, where it can be changed; removed from there, it is again as it comes.",
        "Окна из состава Tessera. Щелчок кладёт окно в вашу раскладку, где его можно менять; убранное оттуда снова станет таким, как было.",
    ),
    ("Microphones", "Микрофоны"),
    ("Sound outputs", "Выходы звука"),
    ("Brightness slider", "Ползунок яркости"),
    ("Clipboard button", "Кнопка буфера обмена"),
    ("Task of the day", "Запись дня"),
    ("List of devices", "Список устройств"),
    ("Launcher", "Поиск программ"),
    ("Player controls", "Кнопки плеера"),
    ("Player tile", "Плитка плеера"),
    ("Microphone slider", "Ползунок микрофона"),
    ("Night light slider", "Ползунок ночного света"),
    ("Panel of the island", "Панель островка"),
    ("Notifications button", "Кнопка уведомлений"),
    ("Overview of workspaces", "Обзор рабочих столов"),
    ("Power plans", "Схемы питания"),
    ("Shut down and restart", "Выключение и перезагрузка"),
    ("Power modes", "Режимы питания"),
    (
        "Who uses the camera and microphone",
        "Кто использует камеру и микрофон",
    ),
    ("List of problems", "Список проблем"),
    ("Profile", "Профиль"),
    ("Foot of the quick settings", "Низ быстрых настроек"),
    ("Switch of a radio", "Выключатель радиомодуля"),
    ("Radios", "Радиомодули"),
    ("Quick search", "Быстрый поиск"),
    ("Separator", "Разделитель"),
    ("Touch keyboard", "Сенсорная клавиатура"),
    ("Volume mixer", "Микшер громкости"),
    ("Volume slider", "Ползунок громкости"),
    (
        "What it holds; a click on one opens its options.",
        "Что в нём; щелчок по виджету открывает его настройки.",
    ),
    (
        "The options of a widget, set wherever it stands. A click on it under Widgets on the bars, Cards or Popups sets one alone.",
        "Настройки виджета сразу во всех местах, где он стоит. Щелчок по нему на страницах «Виджеты на панелях», «Карточки» или «Всплывающие окна» меняет только его.",
    ),
    ("Options of the widgets", "Настройки виджетов"),
    (
        "What a window does by itself: where it opens, how large, on which workspace.",
        "Что окно делает само: где открывается, какого размера, на каком рабочем столе.",
    ),
    ("Turbo is on", "Турбо включено"),
    ("Turbo is off", "Турбо выключено"),
    ("Turbo", "Турбо"),
    ("Open a file", "Открыть файл"),
    ("Everything at hand", "Всё под рукой"),
    ("There is nothing in it yet", "Здесь пока пусто"),
    ("Folder of apps and games", "Папка приложений и игр"),
    ("What it holds", "Что в ней лежит"),
    (
        "Names of apps and games, paths and addresses; a name of your own goes before =",
        "Названия приложений и игр, пути и адреса; своё имя пишется перед =",
    ),
    ("Folder of the disk", "Папка на диске"),
    (
        "A path, or desktop, documents, downloads, pictures, music, videos",
        "Путь или desktop, documents, downloads, pictures, music, videos",
    ),
    ("Tabs by kind", "Вкладки по видам"),
    ("Names under the icons", "Названия под значками"),
    ("At most", "Не больше"),
    (
        "Room for tasks in a popup",
        "Место для задач во всплывающем окне",
    ),
    ("Lists of programs", "Списки программ"),
    (
        "The search finds every program, whether a list shows it or not.",
        "Поиск находит любую программу, даже если её нет в списке.",
    ),
    ("Service programs of Windows", "Служебные программы Windows"),
    (
        "Administration, accessibility, uninstallers and manuals",
        "Администрирование, специальные возможности, удаление программ и справки",
    ),
    ("Never in the lists", "Никогда не показывать в списках"),
    ("Always in the lists", "Всегда показывать в списках"),
    ("Name of a program", "Название программы"),
    ("Search for files", "Поиск файлов"),
    ("Who finds files", "Кто ищет файлы"),
    ("Tessera, by their names", "Tessera, по именам"),
    ("Windows Search", "Поиск Windows"),
    (
        "Tessera's own index needs no service of Windows",
        "Своему индексу Tessera не нужна служба Windows",
    ),
    ("Folders and drives", "Папки и диски"),
    (
        "All drives of the computer while the list is empty",
        "Все диски компьютера, пока список пуст",
    ),
    ("Not searched", "Где не искать"),
    (
        "Paths, or names of folders wherever they lie",
        "Пути или имена папок, где бы они ни лежали",
    ),
    ("Hidden files", "Скрытые файлы"),
    ("Hide from the list", "Скрыть из списка"),
    ("Show in the list", "Показывать в списке"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_the_table_lacks_stays_english() {
        assert_eq!(Language::Russian.say("Quit"), "Выйти");
        assert_eq!(Language::Russian.say("No such text"), "No such text");
        assert_eq!(Language::English.say("Quit"), "Quit");
    }

    #[test]
    fn a_moment_names_its_day_and_month_in_the_language() {
        let now = NaiveDate::from_ymd_opt(2026, 11, 21)
            .and_then(|date| date.and_hms_opt(9, 5, 0))
            .unwrap();
        let moment = |language: Language, format| language.moment(now, format);
        assert_eq!(
            moment(Language::English, "%a %d %b %H:%M"),
            "Sat 21 Nov 09:05"
        );
        assert_eq!(
            moment(Language::Russian, "%a %d %b %H:%M"),
            "Сб 21 ноя 09:05"
        );
        assert_eq!(
            moment(Language::Russian, "%A, %-d %B"),
            "суббота, 21 ноября"
        );
    }

    #[test]
    fn a_language_file_gives_its_name_its_texts_and_its_calendar() {
        let file = r#"
            name = "Deutsch"
            months = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]
            short-weekdays = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"]

            [texts]
            "Quit" = "Beenden"
        "#;
        let tongue: &'static Tongue = Box::leak(Box::new(Tongue::parse("de", file).unwrap()));
        let german = Language::File(tongue);
        assert_eq!((german.code(), german.name()), ("de", "Deutsch"));
        assert_eq!(german.say("Quit"), "Beenden");
        assert_eq!(german.say("No such text"), "No such text");
        let day = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        assert_eq!(german.month(day), "November 2026");
        assert_eq!(german.weekday(Weekday::Sat), "Sa");
        let now = day.and_hms_opt(9, 5, 0).unwrap();
        // The month after a day is the heading one where no other is
        // given, and what the file leaves out stays English.
        assert_eq!(
            german.moment(now, "%a %-d %B, %A %b"),
            "Sa 21 November, Saturday Nov"
        );
    }

    #[test]
    fn a_language_file_with_an_unknown_key_or_too_few_months_is_refused() {
        assert!(Tongue::parse("de", "name = \"Deutsch\"\ncolour = 1\n").is_err());
        assert!(Tongue::parse("de", "name = \"Deutsch\"\nmonths = [\"Januar\"]\n").is_err());
        assert!(Tongue::parse("de", "[texts]\n").is_err());
    }

    #[test]
    fn a_language_is_named_by_letters_and_never_by_a_path() {
        assert_eq!(Language::named("ru"), Some(Language::Russian));
        assert_eq!(Language::named("../config"), None);
        assert_eq!(Language::named(""), None);
    }

    #[test]
    fn the_language_files_that_come_with_tessera_give_the_texts_of_the_table() {
        let files = [
            ("de", include_str!("../../../languages/de.toml")),
            ("es", include_str!("../../../languages/es.toml")),
            ("fr", include_str!("../../../languages/fr.toml")),
            ("uk", include_str!("../../../languages/uk.toml")),
        ];
        for (name, file) in files {
            let tongue = Tongue::parse(name, file).unwrap();
            for (english, _) in RUSSIAN {
                let given = tongue.file.texts.contains_key(*english);
                assert!(given, "`{english}` is not given in `{name}`");
            }
            for english in tongue.file.texts.keys() {
                let known = RUSSIAN.iter().any(|(text, _)| text == english);
                assert!(known, "`{english}` of `{name}` is no text of Tessera");
            }
        }
    }

    #[test]
    fn the_table_gives_each_text_once() {
        for (index, (english, _)) in RUSSIAN.iter().enumerate() {
            let rest = &RUSSIAN[index + 1..];
            let again = rest.iter().any(|(other, _)| other == english);
            assert!(!again, "`{english}` is given twice");
        }
    }

    #[test]
    fn a_language_is_named_by_two_letters() {
        for language in Language::BUILTIN {
            let text = format!("language = \"{}\"", language.code());
            let read: toml::Table = toml::from_str(&text).unwrap();
            let parsed: Language = read["language"].clone().try_into().unwrap();
            assert_eq!(parsed, language);
        }
    }
}
