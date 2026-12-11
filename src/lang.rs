//! Diller: arayüzün hangi dilde yazılacağı ve çevrilmiş metinler.
//!
//! Dil ya elle seçilir (simge menüsü, `G` tuşu, `--lang`) ya da Windows'un görüntüleme dilinden
//! alınır: Windows desteklenen dillerden birindeyse o dil, değilse İngilizce.
//!
//! Arayüz metinlerinin hepsi buradaki tablodadır: her satır bir metin, her sütun bir dil. Yeni
//! bir dil eklemek, `Lang`'a bir değer ve tablolara bir sütun eklemek demektir; sınamalar eksik
//! ya da yer tutucusu uyuşmayan çeviriyi yakalar. Tanılama çıktıları ve hata iletileri
//! (`note!`, `tell!`, `text2!`) bu tabloda değildir: Türkçede Türkçe, öteki dillerde İngilizcedir.

use std::sync::atomic::{AtomicU8, Ordering};

/// Sıra, tablolardaki sütun sırasıdır.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Lang {
    En,
    Tr,
    De,
    Fr,
    Es,
    It,
    Pt,
    Ru,
}

pub const COUNT: usize = 8;
pub const ALL: [Lang; COUNT] = [Lang::En, Lang::Tr, Lang::De, Lang::Fr, Lang::Es, Lang::It, Lang::Pt, Lang::Ru];

impl Lang {
    pub fn index(self) -> usize {
        self as usize
    }

    /// Ayar dosyasında ve `--lang` seçeneğinde kullanılan iki harfli kod.
    pub fn code(self) -> &'static str {
        ["en", "tr", "de", "fr", "es", "it", "pt", "ru"][self.index()]
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let code = code.trim().to_lowercase();
        ALL.into_iter().find(|l| l.code() == code)
    }

    /// Dilin kendi dilindeki adı: menüde hangi dil seçili olursa olsun tanınır.
    pub fn native_name(self) -> &'static str {
        ["English", "Türkçe", "Deutsch", "Français", "Español", "Italiano", "Português", "Русский"][self.index()]
    }

    /// Windows'un dil numarasının birincil kısmından (alt 10 bit) dil; desteklenmiyorsa `None`.
    pub fn from_windows(primary: u16) -> Option<Lang> {
        match primary & 0x3ff {
            0x09 => Some(Lang::En),
            0x1f => Some(Lang::Tr),
            0x07 => Some(Lang::De),
            0x0c => Some(Lang::Fr),
            0x0a => Some(Lang::Es),
            0x10 => Some(Lang::It),
            0x16 => Some(Lang::Pt),
            0x19 => Some(Lang::Ru),
            _ => None,
        }
    }

    /// Sıradaki dil (`G` tuşu).
    pub fn next(self) -> Lang {
        ALL[(self.index() + 1) % COUNT]
    }

    /// Ondalık ayırıcı virgül mü? İngilizce dışındaki dillerin hepsinde öyle.
    fn decimal_comma(self) -> bool {
        self != Lang::En
    }
}

/// Elle seçilen dil: 0 = seçilmedi (Windows'un dili geçerli), öteki değerler dil sırası + 1.
static CHOICE: AtomicU8 = AtomicU8::new(0);

/// Dili seçer; `None` Windows'un görüntüleme diline döner. Uygulamanın her yeri dili buradan
/// okuduğu için seçim çalışırken de değiştirilebilir.
pub fn set(choice: Option<Lang>) {
    CHOICE.store(choice.map(|l| l.index() as u8 + 1).unwrap_or(0), Ordering::Relaxed);
}

/// Elle seçilmiş dil; `None` ise Windows'un dili izleniyor.
pub fn choice() -> Option<Lang> {
    match CHOICE.load(Ordering::Relaxed) {
        0 => None,
        n => ALL.get(n as usize - 1).copied(),
    }
}

/// Windows'un görüntüleme dili; desteklenmeyen bir dilse İngilizce.
#[cfg(windows)]
pub fn system() -> Lang {
    Lang::from_windows(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }).unwrap_or(Lang::En)
}

#[cfg(not(windows))]
pub fn system() -> Lang {
    Lang::En
}

/// Geçerli dil: elle seçilen, yoksa Windows'unki.
pub fn current() -> Lang {
    choice().unwrap_or_else(system)
}

/// Seçim kodu (simge menüsüyle paylaşılır): 0 Windows'un dili, öteki değerler dil sırası + 1.
pub fn choice_code() -> u8 {
    CHOICE.load(Ordering::Relaxed)
}

pub fn choice_from_code(code: u8) -> Option<Lang> {
    match code {
        0 => None,
        n => ALL.get(n as usize - 1).copied(),
    }
}

/// Metindeki `{}` yer tutucularını sırayla doldurur. Biçim, derleme zamanında bilinmeyen
/// (çeviri tablosundan gelen) metinler içindir.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 24);
    let mut rest = template;
    let mut next = 0;
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        out.push_str(args.get(next).copied().unwrap_or(""));
        next += 1;
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// Sayı: İngilizcede ondalık nokta, öteki dillerde virgül.
pub fn number(lang: Lang, x: f32, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, x);
    if lang.decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Yüzde: Türkçede işaret başta (%33), öteki dillerde sonda (33%).
pub fn percent(lang: Lang, x: f32) -> String {
    let n = number(lang, x, if x < 10.0 { 1 } else { 0 });
    if lang == Lang::Tr {
        format!("%{n}")
    } else {
        format!("{n}%")
    }
}

macro_rules! texts {
    ($($key:ident: $en:literal, $tr:literal, $de:literal, $fr:literal, $es:literal, $it:literal, $pt:literal, $ru:literal;)*) => {
        /// Arayüzde görünen metinler.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Msg { $($key),* }

        /// Sütunlar: İngilizce, Türkçe, Almanca, Fransızca, İspanyolca, İtalyanca, Portekizce, Rusça.
        const TABLE: &[[&str; COUNT]] = &[$([$en, $tr, $de, $fr, $es, $it, $pt, $ru]),*];

        #[cfg(test)]
        const KEYS: &[&str] = &[$(stringify!($key)),*];
    };
}

texts! {
    // --- panel
    Aquarium: "AQUARIUM", "AKVARYUM", "AQUARIUM", "AQUARIUM", "ACUARIO", "ACQUARIO", "AQUÁRIO", "АКВАРИУМ";
    Demo: "DEMO", "DEMO", "DEMO", "DÉMO", "DEMO", "DEMO", "DEMO", "ДЕМО";
    Cpu: "CPU", "İşlemci", "CPU", "Processeur", "CPU", "CPU", "CPU", "ЦП";
    Memory: "Memory", "Bellek", "Arbeitsspeicher", "Mémoire", "Memoria", "Memoria", "Memória", "Память";
    Connections: "Connections", "Bağlantı", "Verbindungen", "Connexions", "Conexiones", "Connessioni", "Conexões", "Соединения";
    NoConnections: "none", "yok", "keine", "aucune", "ninguna", "nessuna", "nenhuma", "нет";
    StatsLine: "{} processes  ·  {} fish  ·  {} connections", "{} süreç  ·  {} balık  ·  {} bağlantı", "{} Prozesse  ·  {} Fische  ·  {} Verbindungen", "{} processus  ·  {} poissons  ·  {} connexions", "{} procesos  ·  {} peces  ·  {} conexiones", "{} processi  ·  {} pesci  ·  {} connessioni", "{} processos  ·  {} peixes  ·  {} conexões", "Процессы: {}  ·  Рыбы: {}  ·  Соединения: {}";
    UnitGb: "GB", "GB", "GB", "Go", "GB", "GB", "GB", "ГБ";
    UnitMb: "MB", "MB", "MB", "Mo", "MB", "MB", "MB", "МБ";

    // --- bilgi kartları
    ProcessCount: "{} processes", "{} süreç", "{} Prozesse", "{} processus", "{} procesos", "{} processi", "{} processos", "процессов: {}";
    ConnectionCount: "{} connections", "{} bağlantı", "{} Verbindungen", "{} connexions", "{} conexiones", "{} connessioni", "{} conexões", "соединений: {}";
    LabelledHint: "These fish are labelled in the tank", "Bu balıkların adları akvaryumda yazıyor", "Diese Fische sind im Aquarium beschriftet", "Ces poissons sont étiquetés dans l'aquarium", "Estos peces están etiquetados en el acuario", "Questi pesci sono etichettati nell'acquario", "Estes peixes estão identificados no aquário", "Эти рыбы подписаны в аквариуме";
    MorePrograms: "+{} more programs", "+{} program daha", "+{} weitere Programme", "+{} autres programmes", "+{} programas más", "+{} altri programmi", "+{} outros programas", "Ещё программ: {}";
    OtherCountries: "Other countries", "Öteki ülkeler", "Weitere Länder", "Autres pays", "Otros países", "Altri paesi", "Outros países", "Другие страны";
    MoreCountries: "+{} more countries", "+{} ülke daha", "+{} weitere Länder", "+{} autres pays", "+{} países más", "+{} altri paesi", "+{} outros países", "Ещё стран: {}";
    UnknownCountry: "Unknown", "Bilinmiyor", "Unbekannt", "Inconnu", "Desconocido", "Sconosciuto", "Desconhecido", "Неизвестно";

    // --- bildirimler
    LabelsBig: "Labels: big fish", "Etiketler: büyük balıklar", "Namen: große Fische", "Noms : gros poissons", "Nombres: peces grandes", "Nomi: pesci grandi", "Nomes: peixes grandes", "Подписи: крупные рыбы";
    LabelsAll: "Labels: all", "Etiketler: hepsi", "Namen: alle", "Noms : tous", "Nombres: todos", "Nomi: tutti", "Nomes: todos", "Подписи: все";
    LabelsOff: "Labels: off", "Etiketler: kapalı", "Namen: aus", "Noms : masqués", "Nombres: ocultos", "Nomi: nascosti", "Nomes: ocultos", "Подписи: выкл.";
    PanelOn: "Panel: on", "Panel: açık", "Panel: an", "Panneau : affiché", "Panel: visible", "Pannello: visibile", "Painel: visível", "Панель: вкл.";
    PanelOff: "Panel: off", "Panel: kapalı", "Panel: aus", "Panneau : masqué", "Panel: oculto", "Pannello: nascosto", "Painel: oculto", "Панель: выкл.";
    TimeMorning: "Morning", "Sabah", "Morgen", "Matin", "Mañana", "Mattina", "Manhã", "Утро";
    TimeNoon: "Noon", "Öğle", "Mittag", "Midi", "Mediodía", "Mezzogiorno", "Meio-dia", "Полдень";
    TimeSunset: "Sunset", "Gün batımı", "Sonnenuntergang", "Coucher du soleil", "Atardecer", "Tramonto", "Pôr do sol", "Закат";
    TimeNight: "Night", "Gece", "Nacht", "Nuit", "Noche", "Notte", "Noite", "Ночь";
    TimeSystemClock: "Time: system clock", "Saat: bilgisayarın saati", "Zeit: Systemuhr", "Heure : horloge du système", "Hora: reloj del sistema", "Ora: orologio di sistema", "Hora: relógio do sistema", "Время: системные часы";
    DemoData: "Demo data", "Demo verisi", "Demodaten", "Données de démonstration", "Datos de demostración", "Dati dimostrativi", "Dados de demonstração", "Демо-данные";
    RealProcesses: "Real processes", "Gerçek süreçler", "Echte Prozesse", "Processus réels", "Procesos reales", "Processi reali", "Processos reais", "Настоящие процессы";
    LanguageIs: "Language: {}", "Dil: {}", "Sprache: {}", "Langue : {}", "Idioma: {}", "Lingua: {}", "Idioma: {}", "Язык: {}";
    LanguageFollowsWindows: "Language: follows Windows ({})", "Dil: Windows'un dili ({})", "Sprache: wie Windows ({})", "Langue : celle de Windows ({})", "Idioma: el de Windows ({})", "Lingua: quella di Windows ({})", "Idioma: o do Windows ({})", "Язык: как в Windows ({})";
    JoinedTank: "{} joined the tank", "{} akvaryuma girdi", "{} ist jetzt im Aquarium", "{} rejoint l'aquarium", "{} entra en el acuario", "{} entra nell'acquario", "{} entra no aquário", "{} теперь в аквариуме";
    SwamAway: "{} swam away", "{} yüzüp gitti", "{} schwimmt davon", "{} quitte l'aquarium", "{} se va nadando", "{} lascia l'acquario", "{} vai embora nadando", "{} уплывает";
    BecameWhale: "{} grew into a whale", "{} balinaya dönüştü", "{} ist zum Wal geworden", "{} est devenu une baleine", "{} se ha convertido en ballena", "{} è diventato una balena", "{} virou uma baleia", "{} теперь кит";
    OneScreenOnly: "Only one screen is connected", "Tek ekran bağlı", "Nur ein Bildschirm angeschlossen", "Un seul écran est connecté", "Solo hay una pantalla conectada", "È collegato un solo schermo", "Só há uma tela conectada", "Подключён только один экран";
    ScreenIs: "Screen: {}", "Ekran: {}", "Bildschirm: {}", "Écran : {}", "Pantalla: {}", "Schermo: {}", "Tela: {}", "Экран: {}";
    ScreenIsLater: "Screen: {} (in wallpaper mode)", "Ekran: {} (duvar kâğıdı modunda)", "Bildschirm: {} (im Hintergrundbild-Modus)", "Écran : {} (en mode fond d'écran)", "Pantalla: {} (en modo fondo de pantalla)", "Schermo: {} (in modalità sfondo)", "Tela: {} (no modo papel de parede)", "Экран: {} (в режиме обоев)";
    AutostartOn: "Will start as wallpaper with Windows", "Windows açılınca duvar kâğıdı olarak başlayacak", "Startet künftig mit Windows als Hintergrundbild", "Démarrera avec Windows comme fond d'écran", "Se iniciará con Windows como fondo de pantalla", "Si avvierà con Windows come sfondo", "Vai iniciar com o Windows como papel de parede", "Будет запускаться с Windows как обои";
    AutostartOff: "Autostart turned off", "Açılışta başlatma kapatıldı", "Autostart ausgeschaltet", "Démarrage automatique désactivé", "Inicio automático desactivado", "Avvio automatico disattivato", "Início automático desativado", "Автозапуск отключён";
    Saved: "Saved: {}", "Kaydedildi: {}", "Gespeichert: {}", "Enregistré : {}", "Guardado: {}", "Salvato: {}", "Salvo: {}", "Сохранено: {}";
    NotSaved: "Could not save: {}", "Kaydedilemedi: {}", "Speichern fehlgeschlagen: {}", "Échec de l'enregistrement : {}", "No se pudo guardar: {}", "Impossibile salvare: {}", "Não foi possível salvar: {}", "Не удалось сохранить: {}";

    // --- yardım satırı
    HelpWallpaper: "Hover over the clay pot to learn what everything means   ·   Settings and exit: the fish icon in the notification area", "Her şeyin ne anlama geldiğini öğrenmek için kil testinin üstüne gel   ·   Ayarlar ve çıkış: bildirim alanındaki balık simgesi", "Fahr über den Tonkrug, um zu erfahren, was alles bedeutet   ·   Einstellungen und Beenden: das Fischsymbol im Infobereich", "Survolez la jarre en terre pour savoir ce que tout signifie   ·   Réglages et sortie : l'icône poisson de la zone de notification", "Pasa el ratón sobre la vasija de barro para saber qué significa todo   ·   Ajustes y salir: el icono del pez en el área de notificación", "Passa sopra l'anfora di terracotta per scoprire cosa significa tutto   ·   Impostazioni e uscita: l'icona del pesce nell'area di notifica", "Passe o mouse sobre o jarro de barro para saber o que tudo significa   ·   Configurações e saída: o ícone de peixe na área de notificação", "Наведите курсор на глиняный кувшин, чтобы узнать, что всё означает   ·   Настройки и выход: значок рыбы в области уведомлений";
    HelpWindow: "Hover over the clay pot to learn what everything means  ·  Esc: quit", "Her şeyin ne anlama geldiğini öğrenmek için kil testinin üstüne gel  ·  Esc: çıkış", "Fahr über den Tonkrug, um zu erfahren, was alles bedeutet  ·  Esc: Beenden", "Survolez la jarre en terre pour savoir ce que tout signifie  ·  Échap : quitter", "Pasa el ratón sobre la vasija de barro para saber qué significa todo  ·  Esc: salir", "Passa sopra l'anfora di terracotta per scoprire cosa significa tutto  ·  Esc: esci", "Passe o mouse sobre o jarro de barro para saber o que tudo significa  ·  Esc: sair", "Наведите курсор на глиняный кувшин, чтобы узнать, что всё означает  ·  Esc: выход";

    // --- simge menüsü
    MenuWallpaper: "Wallpaper mode", "Duvar kâğıdı modu", "Hintergrundbild-Modus", "Mode fond d'écran", "Modo fondo de pantalla", "Modalità sfondo", "Modo papel de parede", "Режим обоев";
    MenuFullscreen: "Fullscreen window", "Tam ekran pencere", "Vollbildfenster", "Fenêtre plein écran", "Ventana a pantalla completa", "Finestra a schermo intero", "Janela em tela cheia", "Полноэкранное окно";
    MenuScreen: "Screen", "Ekran", "Bildschirm", "Écran", "Pantalla", "Schermo", "Tela", "Экран";
    MenuAllScreens: "All screens (one wide aquarium)", "Bütün ekranlar (tek geniş akvaryum)", "Alle Bildschirme (ein breites Aquarium)", "Tous les écrans (un seul grand aquarium)", "Todas las pantallas (un solo acuario ancho)", "Tutti gli schermi (un unico acquario largo)", "Todas as telas (um único aquário largo)", "Все экраны (один широкий аквариум)";
    MenuPanel: "Info panel", "Bilgi paneli", "Infopanel", "Panneau d'informations", "Panel de información", "Pannello informativo", "Painel de informações", "Информационная панель";
    MenuLabels: "Labels: big / all / off", "Etiketler: büyükler / hepsi / kapalı", "Namen: große / alle / aus", "Noms : gros / tous / masqués", "Nombres: grandes / todos / ocultos", "Nomi: grandi / tutti / nascosti", "Nomes: grandes / todos / ocultos", "Подписи: крупные / все / выкл.";
    MenuTime: "Time of day: auto / morning / noon / sunset / night", "Günün saati: otomatik / sabah / öğle / akşam / gece", "Tageszeit: automatisch / Morgen / Mittag / Abend / Nacht", "Moment de la journée : auto / matin / midi / soir / nuit", "Hora del día: auto / mañana / mediodía / atardecer / noche", "Ora del giorno: auto / mattina / mezzogiorno / tramonto / notte", "Hora do dia: auto / manhã / meio-dia / pôr do sol / noite", "Время суток: авто / утро / полдень / закат / ночь";
    MenuDemo: "Demo data (hide your own programs)", "Demo verisi (kendi programlarını gizle)", "Demodaten (eigene Programme verbergen)", "Données de démo (masquer vos programmes)", "Datos de demostración (oculta tus programas)", "Dati dimostrativi (nasconde i tuoi programmi)", "Dados de demonstração (oculta seus programas)", "Демо-данные (скрыть свои программы)";
    MenuScreenshot: "Save a screenshot", "Ekran görüntüsü kaydet", "Screenshot speichern", "Enregistrer une capture d'écran", "Guardar una captura", "Salva uno screenshot", "Salvar uma captura de tela", "Сохранить снимок экрана";
    MenuLanguage: "Language", "Dil", "Sprache", "Langue", "Idioma", "Lingua", "Idioma", "Язык";
    MenuLanguageAuto: "Follow Windows", "Windows'un dili", "Wie Windows", "Celle de Windows", "El de Windows", "Quella di Windows", "O do Windows", "Как в Windows";
    MenuAutostart: "Start as wallpaper when Windows starts", "Windows açılınca duvar kâğıdı olarak başlat", "Mit Windows als Hintergrundbild starten", "Démarrer avec Windows comme fond d'écran", "Iniciar con Windows como fondo de pantalla", "Avvia con Windows come sfondo", "Iniciar com o Windows como papel de parede", "Запускать с Windows как обои";
    MenuQuit: "Quit", "Çıkış", "Beenden", "Quitter", "Salir", "Esci", "Sair", "Выход";

    // --- ekranlar
    MainScreen: "Main screen ({})", "Ana ekran ({})", "Hauptbildschirm ({})", "Écran principal ({})", "Pantalla principal ({})", "Schermo principale ({})", "Tela principal ({})", "Основной экран ({})";
    ScreenNumber: "Screen {} ({})", "{}. ekran ({})", "Bildschirm {} ({})", "Écran {} ({})", "Pantalla {} ({})", "Schermo {} ({})", "Tela {} ({})", "Экран {} ({})";
    ScreenNumberSide: "Screen {}, {} ({})", "{}. ekran, {} ({})", "Bildschirm {}, {} ({})", "Écran {}, {} ({})", "Pantalla {}, {} ({})", "Schermo {}, {} ({})", "Tela {}, {} ({})", "Экран {}, {} ({})";
    SideRight: "right", "sağda", "rechts", "à droite", "a la derecha", "a destra", "à direita", "справа";
    SideLeft: "left", "solda", "links", "à gauche", "a la izquierda", "a sinistra", "à esquerda", "слева";
    SideBelow: "below", "altta", "unten", "en bas", "abajo", "in basso", "abaixo", "снизу";
    SideAbove: "above", "üstte", "oben", "en haut", "arriba", "in alto", "acima", "сверху";
    AllScreens: "All screens", "Bütün ekranlar", "Alle Bildschirme", "Tous les écrans", "Todas las pantallas", "Tutti gli schermi", "Todas as telas", "Все экраны";

    // --- balık türleri
    FishSardine: "Sardine", "Sardalya", "Sardine", "Sardine", "Sardina", "Sardina", "Sardinha", "Сардина";
    FishBream: "Gilthead bream", "Çipura", "Goldbrasse", "Daurade royale", "Dorada", "Orata", "Dourada", "Дорада";
    FishClown: "Clownfish", "Palyaço balığı", "Clownfisch", "Poisson-clown", "Pez payaso", "Pesce pagliaccio", "Peixe-palhaço", "Рыба-клоун";
    FishBlueTang: "Blue tang", "Mavi cerrah balığı", "Paletten-Doktorfisch", "Chirurgien bleu", "Pez cirujano azul", "Pesce chirurgo blu", "Cirurgião-azul", "Синий хирург";
    FishYellowTang: "Yellow tang", "Sarı cerrah balığı", "Gelber Doktorfisch", "Chirurgien jaune", "Pez cirujano amarillo", "Pesce chirurgo giallo", "Cirurgião-amarelo", "Жёлтый хирург";
    FishIdol: "Moorish idol", "Mağribi idol balığı", "Halfterfisch", "Idole maure", "Ídolo moro", "Idolo moresco", "Ídolo-mourisco", "Мавританский идол";
    FishBonito: "Bonito", "Palamut", "Bonito", "Bonite", "Bonito", "Palamita", "Bonito", "Пеламида";
    FishGrouper: "Grouper", "Orfoz", "Zackenbarsch", "Mérou", "Mero", "Cernia", "Garoupa", "Групер";
    FishShark: "Blacktip reef shark", "Köpekbalığı", "Schwarzspitzen-Riffhai", "Requin à pointes noires", "Tiburón de puntas negras", "Squalo pinna nera", "Tubarão-de-pontas-negras", "Рифовая акула";
    FishWhale: "Humpback whale", "Kambur balina", "Buckelwal", "Baleine à bosse", "Ballena jorobada", "Megattera", "Baleia-jubarte", "Горбатый кит";
    FishManta: "Manta ray", "Manta vatozu", "Mantarochen", "Raie manta", "Mantarraya", "Manta", "Raia-manta", "Манта";
    FishChromis: "Chromis", "Kromis", "Chromis", "Chromis", "Cromis", "Castagnola", "Cromis", "Хромис";
    FishLionfish: "Lionfish", "Aslan balığı", "Rotfeuerfisch", "Poisson-lion", "Pez león", "Pesce scorpione", "Peixe-leão", "Крылатка";
    FishOctopus: "Octopus", "Ahtapot", "Krake", "Pieuvre", "Pulpo", "Polpo", "Polvo", "Осьминог";
    // Fleet fork.
    LegendTitle: "How to read the aquarium", "Akvaryum nasıl okunur", "So liest du das Aquarium", "Comment lire l'aquarium", "Cómo leer el acuario", "Come leggere l'acquario", "Como ler o aquário", "Как читать аквариум";
    LgFishK: "Fish", "Balık", "Fisch", "Poisson", "Pez", "Pesce", "Peixe", "Рыба";
    LgFishV: "a running program; one with many processes swims as a school", "çalışan bir program; çok süreçli olanlar sürü hâlinde yüzer", "ein laufendes Programm; eins mit vielen Prozessen schwimmt im Schwarm", "un programme en cours; s'il a beaucoup de processus, il nage en banc", "un programa en marcha; si tiene muchos procesos nada en cardumen", "un programma in esecuzione; se ha molti processi nuota in banco", "um programa em execução; com muitos processos, nada em cardume", "запущенная программа; программа из многих процессов плывёт стаей";
    LgSpeciesK: "Species", "Tür", "Art", "Espèce", "Especie", "Specie", "Espécie", "Вид";
    LgSpeciesV: "the kind of program: browser, editor, game, system, ...", "programın türü: tarayıcı, düzenleyici, oyun, sistem, ...", "die Art des Programms: Browser, Editor, Spiel, System, ...", "le type de programme : navigateur, éditeur, jeu, système, ...", "el tipo de programa: navegador, editor, juego, sistema, ...", "il tipo di programma: browser, editor, gioco, sistema, ...", "o tipo de programa: navegador, editor, jogo, sistema, ...", "тип программы: браузер, редактор, игра, система, ...";
    LgSizeK: "Size", "Boyut", "Größe", "Taille", "Tamaño", "Dimensione", "Tamanho", "Размер";
    LgSizeV: "memory in use; past 2 GB a program becomes a whale", "kullanılan bellek; 2 GB'ı aşan program balinaya dönüşür", "belegter Speicher; ab 2 GB wird ein Programm zum Wal", "mémoire utilisée ; au-delà de 2 Go, le programme devient une baleine", "memoria en uso; pasados 2 GB el programa se vuelve ballena", "memoria in uso; oltre 2 GB il programma diventa una balena", "memória em uso; acima de 2 GB o programa vira uma baleia", "занятая память; после 2 ГБ программа становится китом";
    LgSpeedK: "Speed", "Hız", "Tempo", "Vitesse", "Velocidad", "Velocità", "Velocidade", "Скорость";
    LgSpeedV: "CPU use; small bubbles from the gills = working hard", "işlemci kullanımı; solungaçtan çıkan küçük kabarcıklar = yoğun çalışma", "CPU-Last; kleine Blasen aus den Kiemen = arbeitet hart", "utilisation du processeur ; petites bulles des ouïes = travaille dur", "uso de CPU; burbujas pequeñas de las branquias = trabaja duro", "uso della CPU; bollicine dalle branchie = lavora sodo", "uso da CPU; bolhinhas das guelras = trabalhando muito", "загрузка ЦП; мелкие пузырьки из жабр = много работы";
    LgFlagK: "Flag bubble", "Bayraklı kabarcık", "Flaggenblase", "Bulle drapeau", "Burbuja con bandera", "Bolla con bandiera", "Bolha com bandeira", "Пузырь с флагом";
    LgFlagV: "a network connection; the flag is the far end's country (LAN = home)", "bir ağ bağlantısı; bayrak karşı ucun ülkesidir (LAN = ev ağı)", "eine Netzwerkverbindung; die Flagge ist das Land der Gegenseite (LAN = Heimnetz)", "une connexion réseau ; le drapeau est le pays de l'autre bout (LAN = maison)", "una conexión de red; la bandera es el país del otro extremo (LAN = casa)", "una connessione di rete; la bandiera è il paese dell'altro capo (LAN = casa)", "uma conexão de rede; a bandeira é o país da outra ponta (LAN = casa)", "сетевое соединение; флаг — страна другой стороны (LAN = домашняя сеть)";
    LgCountK: "Bubble count", "Kabarcık sayısı", "Anzahl der Blasen", "Nombre de bulles", "Cantidad de burbujas", "Numero di bolle", "Quantidade de bolhas", "Число пузырей";
    LgCountV: "network traffic: more bubbles = more bytes per second", "ağ trafiği: daha çok kabarcık = saniyede daha çok bayt", "Netzwerkverkehr: mehr Blasen = mehr Bytes pro Sekunde", "trafic réseau : plus de bulles = plus d'octets par seconde", "tráfico de red: más burbujas = más bytes por segundo", "traffico di rete: più bolle = più byte al secondo", "tráfego de rede: mais bolhas = mais bytes por segundo", "сетевой трафик: больше пузырей = больше байт в секунду";
    LgRedK: "Red bubbles", "Kırmızı kabarcıklar", "Rote Blasen", "Bulles rouges", "Burbujas rojas", "Bolle rosse", "Bolhas vermelhas", "Красные пузыри";
    LgRedV: "traffic suddenly 8x its normal and over 1 MB/s; a notice pops up", "trafik birden olağanın 8 katına ve 1 MB/s üstüne çıktı; bir uyarı belirir", "Verkehr plötzlich 8x so hoch wie sonst und über 1 MB/s; ein Hinweis erscheint", "trafic soudain 8x supérieur à la normale et au-delà de 1 Mo/s ; un avis s'affiche", "tráfico de pronto 8 veces lo normal y más de 1 MB/s; aparece un aviso", "traffico all'improvviso 8 volte il normale e oltre 1 MB/s; compare un avviso", "tráfego de repente 8x o normal e acima de 1 MB/s; aparece um aviso", "трафик вдруг в 8 раз выше обычного и больше 1 МБ/с; появляется уведомление";
    LgLionK: "Lionfish", "Aslan balığı", "Rotfeuerfisch", "Poisson-lion", "Pez león", "Pesce leone", "Peixe-leão", "Крылатка";
    LgLionV: "a fleet laptop; its colour and pattern name the machine", "filodaki bir dizüstü; rengi ve deseni makineyi belirtir", "ein Laptop der Flotte; Farbe und Muster benennen den Rechner", "un portable de la flotte ; sa couleur et son motif désignent la machine", "un portátil de la flota; su color y dibujo indican el equipo", "un portatile della flotta; colore e motivo indicano la macchina", "um notebook da frota; a cor e o padrão indicam a máquina", "ноутбук из парка; цвет и узор обозначают машину";
    LgLionSizeK: "Lionfish size", "Aslan balığı boyu", "Größe des Feuerfischs", "Taille du poisson-lion", "Tamaño del pez león", "Dimensione del pesce leone", "Tamanho do peixe-leão", "Размер крылатки";
    LgLionSizeV: "RAM in use on that machine; speed = its CPU load", "o makinede kullanılan bellek; hız = işlemci yükü", "belegter Arbeitsspeicher des Rechners; Tempo = seine CPU-Last", "mémoire utilisée sur la machine ; vitesse = charge de son processeur", "memoria en uso en ese equipo; velocidad = su carga de CPU", "memoria in uso sulla macchina; velocità = carico della sua CPU", "memória em uso na máquina; velocidade = carga da CPU", "занятая память на машине; скорость = загрузка её ЦП";
    LgClearK: "Clear bubbles", "Saydam kabarcıklar", "Klare Blasen", "Bulles transparentes", "Burbujas transparentes", "Bolle trasparenti", "Bolhas transparentes", "Прозрачные пузыри";
    LgClearV: "a fleet machine's traffic (no countries for whole machines)", "filo makinesinin trafiği (makine bütünü için ülke bilgisi yok)", "Verkehr eines Flottenrechners (für ganze Rechner gibt es keine Länder)", "trafic d'une machine de la flotte (pas de pays pour une machine entière)", "tráfico de un equipo de la flota (sin países para equipos enteros)", "traffico di una macchina della flotta (nessun paese per macchine intere)", "tráfego de uma máquina da frota (sem países para máquinas inteiras)", "трафик машины из парка (для целой машины страны неизвестны)";
    LgDeadK: "Belly-up, grey", "Ters dönmüş, gri", "Bauch oben, grau", "Ventre en l'air, gris", "Panza arriba, gris", "A pancia in su, grigio", "De barriga para cima, cinza", "Брюхом вверх, серая";
    LgDeadV: "that fleet machine is offline; hover it for since when", "o filo makinesi çevrimdışı; ne zamandan beri olduğu için üstüne gel", "dieser Flottenrechner ist offline; darüberfahren zeigt seit wann", "cette machine de la flotte est hors ligne ; survolez-la pour voir depuis quand", "ese equipo de la flota está sin conexión; pasa el ratón para ver desde cuándo", "quella macchina della flotta è offline; passaci sopra per vedere da quando", "essa máquina da frota está offline; passe o mouse para ver desde quando", "эта машина парка не в сети; наведите курсор, чтобы узнать с какого времени";
    LgBurstK: "Burst of bubbles", "Kabarcık patlaması", "Blasenwolke", "Nuée de bulles", "Ráfaga de burbujas", "Raffica di bolle", "Rajada de bolhas", "Облако пузырей";
    LgBurstV: "a fish changing species, e.g. growing into a whale", "türü değişen bir balık, örneğin balinaya dönüşen", "ein Fisch wechselt die Art, z. B. wird er zum Wal", "un poisson change d'espèce, par ex. devient une baleine", "un pez cambia de especie, p. ej. se vuelve ballena", "un pesce cambia specie, ad es. diventa una balena", "um peixe mudando de espécie, ex. virando baleia", "рыба меняет вид, например становится китом";
    LgSandK: "Sand bubbles", "Kumdan kabarcıklar", "Blasen aus dem Sand", "Bulles du sable", "Burbujas de la arena", "Bolle dalla sabbia", "Bolhas da areia", "Пузыри из песка";
    LgSandV: "just scenery", "yalnızca dekor", "nur Kulisse", "simple décor", "solo decorado", "solo scenografia", "apenas cenário", "просто декорация";
    LgPanelK: "Panel", "Panel", "Panel", "Panneau", "Panel", "Pannello", "Painel", "Панель";
    LgPanelV: "this PC's CPU, memory and top countries; hover a flag to light up its fish", "bu bilgisayarın işlemcisi, belleği ve başlıca ülkeleri; bayrağın üstüne gel, balıkları parlasın", "CPU, Speicher und wichtigste Länder dieses PCs; über eine Flagge fahren hebt ihre Fische hervor", "processeur, mémoire et principaux pays de ce PC ; survolez un drapeau pour éclairer ses poissons", "CPU, memoria y países principales de este PC; pasa sobre una bandera para resaltar sus peces", "CPU, memoria e paesi principali di questo PC; passa su una bandiera per evidenziarne i pesci", "CPU, memória e principais países deste PC; passe sobre uma bandeira para destacar os peixes", "ЦП, память и главные страны этого ПК; наведите на флаг, чтобы подсветить его рыб";
    LgLeftK: "Left click", "Sol tık", "Linksklick", "Clic gauche", "Clic izquierdo", "Clic sinistro", "Clique esquerdo", "Левый щелчок";
    LgLeftV: "drop food where you click; nearby fish come to eat", "tıkladığın yere yem atar; yakındaki balıklar yemeye gelir", "streut Futter an die Stelle; Fische in der Nähe kommen fressen", "fait tomber de la nourriture ; les poissons proches viennent manger", "suelta comida donde haces clic; los peces cercanos vienen a comer", "lascia cadere cibo dove clicchi; i pesci vicini vengono a mangiare", "solta comida onde você clica; peixes próximos vêm comer", "бросает корм; ближние рыбы приплывают поесть";
    LgMiddleK: "Middle click", "Orta tık", "Mittelklick", "Clic du milieu", "Clic central", "Clic centrale", "Clique do meio", "Средний щелчок";
    LgMiddleV: "startle the fish (in a window: right click)", "balıkları ürkütür (pencerede: sağ tık)", "erschreckt die Fische (im Fenster: Rechtsklick)", "effraie les poissons (dans une fenêtre : clic droit)", "asusta a los peces (en una ventana: clic derecho)", "spaventa i pesci (in una finestra: clic destro)", "assusta os peixes (numa janela: clique direito)", "пугает рыб (в окне: правый щелчок)";
    LgHoverK: "Hover a fish", "Balığın üstüne gel", "Über einen Fisch fahren", "Survoler un poisson", "Pasar sobre un pez", "Passare su un pesce", "Passar sobre um peixe", "Навести на рыбу";
    LgHoverV: "its program, memory, CPU, traffic and countries", "programı, belleği, işlemcisi, trafiği ve ülkeleri", "Programm, Speicher, CPU, Verkehr und Länder", "son programme, sa mémoire, son processeur, son trafic et ses pays", "su programa, memoria, CPU, tráfico y países", "programma, memoria, CPU, traffico e paesi", "programa, memória, CPU, tráfego e países", "программа, память, ЦП, трафик и страны";
    LgSettingsK: "Settings, exit", "Ayarlar, çıkış", "Einstellungen, Beenden", "Réglages, quitter", "Ajustes, salir", "Impostazioni, uscita", "Configurações, sair", "Настройки, выход";
    LgSettingsV: "the fish icon in the notification area (as a wallpaper)", "bildirim alanındaki balık simgesi (duvar kâğıdıyken)", "das Fischsymbol im Infobereich (als Hintergrundbild)", "l'icône poisson dans la zone de notification (en fond d'écran)", "el icono del pez en el área de notificación (como fondo)", "l'icona del pesce nell'area di notifica (come sfondo)", "o ícone de peixe na área de notificação (como papel de parede)", "значок рыбы в области уведомлений (в режиме обоев)";
    LgWindowK: "Window mode", "Pencere modu", "Fenstermodus", "Mode fenêtre", "Modo ventana", "Modalità finestra", "Modo janela", "Оконный режим";
    LgWindowV: "double-click that fish icon, or untick Wallpaper mode in its menu;", "o balık simgesine çift tıkla ya da menüsünde Duvar kâğıdı modunu kaldır;", "doppelklicke das Fischsymbol oder entferne im Menü den Hintergrundbild-Modus;", "double-cliquez l'icône poisson ou décochez Mode fond d'écran dans son menu ;", "haz doble clic en el icono del pez o desmarca Modo fondo en su menú;", "fai doppio clic sull'icona del pesce o togli Modalità sfondo dal suo menu;", "clique duas vezes no ícone de peixe ou desmarque Modo papel de parede no menu;", "дважды щёлкните значок рыбы или снимите в меню «Режим обоев»;";
    LgWindowV2: "W in the window goes back to wallpaper. Keys only work in a window", "pencerede W duvar kâğıdına döner. Tuşlar yalnızca pencerede çalışır", "W im Fenster macht es wieder zum Hintergrund. Tasten wirken nur im Fenster", "W dans la fenêtre revient au fond d'écran. Les touches ne marchent qu'en fenêtre", "W en la ventana vuelve al fondo. Las teclas solo funcionan en ventana", "W nella finestra torna allo sfondo. I tasti funzionano solo in finestra", "W na janela volta ao papel de parede. As teclas só funcionam em janela", "W в окне возвращает обои. Клавиши работают только в окне";
    LgKeysK: "Keys (window)", "Tuşlar (pencere)", "Tasten (Fenster)", "Touches (fenêtre)", "Teclas (ventana)", "Tasti (finestra)", "Teclas (janela)", "Клавиши (окно)";
    LgKeysV: "P fleet look, L labels, H panel, T time of day, D demo, S save image,", "P filo görünümü, L etiketler, H panel, T gün saati, D demo, S görüntü kaydet,", "P Flottenansicht, L Namen, H Panel, T Tageszeit, D Demo, S Bild speichern,", "P aspect de la flotte, L étiquettes, H panneau, T heure, D démo, S image,", "P aspecto de la flota, L etiquetas, H panel, T hora del día, D demo, S imagen,", "P aspetto flotta, L etichette, H pannello, T ora del giorno, D demo, S immagine,", "P visual da frota, L rótulos, H painel, T hora do dia, D demo, S imagem,", "P вид парка, L подписи, H панель, T время суток, D демо, S снимок,";
    LgKeysV2: "W wallpaper, F11 fullscreen, M screen, G language, Esc quit", "W duvar kâğıdı, F11 tam ekran, M ekran, G dil, Esc çıkış", "W Hintergrundbild, F11 Vollbild, M Bildschirm, G Sprache, Esc Beenden", "W fond d'écran, F11 plein écran, M écran, G langue, Échap quitter", "W fondo, F11 pantalla completa, M pantalla, G idioma, Esc salir", "W sfondo, F11 schermo intero, M schermo, G lingua, Esc esci", "W papel de parede, F11 tela cheia, M tela, G idioma, Esc sair", "W обои, F11 во весь экран, M экран, G язык, Esc выход";
    FleetLook: "Fleet: {}", "Filo: {}", "Flotte: {}", "Flotte : {}", "Flota: {}", "Flotta: {}", "Frota: {}", "Парк: {}";
    StyleColor: "coloured fish", "renkli balık", "farbige Fische", "poissons colorés", "peces de colores", "pesci colorati", "peixes coloridos", "цветные рыбы";
    StyleUnique: "lionfish", "aslan balığı", "Rotfeuerfische", "poissons-lions", "peces león", "pesci leone", "peixes-leão", "крылатки";
    StyleOctopus: "octopus", "ahtapot", "Kraken", "pieuvres", "pulpos", "polpi", "polvos", "осьминоги";
    StyleMixed: "mixed", "karışık", "gemischt", "mélange", "mezcla", "misto", "misto", "вперемешку";
    UnusualTraffic: "{}: unusual network traffic ({})", "{}: olağandışı ağ trafiği ({})", "{}: ungewöhnlicher Netzwerkverkehr ({})", "{} : trafic réseau inhabituel ({})", "{}: tráfico de red inusual ({})", "{}: traffico di rete insolito ({})", "{}: tráfego de rede incomum ({})", "{}: необычный сетевой трафик ({})";
    Traffic: "Traffic", "Trafik", "Datenverkehr", "Trafic", "Tráfico", "Traffico", "Tráfego", "Трафик";
    OfflineSince: "offline since {}", "{} saatinden beri çevrimdışı", "offline seit {}", "hors ligne depuis {}", "sin conexión desde {}", "offline dalle {}", "offline desde {}", "не в сети с {}";
    FleetMachine: "Fleet machine", "Filo makinesi", "Flottenrechner", "Machine de la flotte", "Equipo de la flota", "Macchina della flotta", "Máquina da frota", "Машина парка";
    CpuTemp: "CPU temperature", "İşlemci sıcaklığı", "CPU-Temperatur", "Température CPU", "Temperatura CPU", "Temperatura CPU", "Temperatura da CPU", "Температура ЦП";

    // --- Windows'un kendi programlarının okunaklı adları
    ProgDefenderNetwork: "Defender network inspection", "Defender ağ denetimi", "Defender-Netzwerkinspektion", "Inspection réseau de Defender", "Inspección de red de Defender", "Ispezione di rete di Defender", "Inspeção de rede do Defender", "Проверка сети Defender";
    ProgWindowsSecurity: "Windows Security", "Windows Güvenliği", "Windows-Sicherheit", "Sécurité Windows", "Seguridad de Windows", "Sicurezza di Windows", "Segurança do Windows", "Безопасность Windows";
    ProgExplorer: "Windows Explorer", "Windows Gezgini", "Windows-Explorer", "Explorateur Windows", "Explorador de Windows", "Esplora risorse", "Explorador do Windows", "Проводник";
    ProgWindowManager: "Desktop Window Manager", "Masaüstü Pencere Yöneticisi", "Desktopfenster-Manager", "Gestionnaire de fenêtres du Bureau", "Administrador de ventanas del escritorio", "Gestione finestre desktop", "Gerenciador de Janelas da Área de Trabalho", "Диспетчер окон рабочего стола";
    ProgKernel: "Windows kernel", "Windows çekirdeği", "Windows-Kernel", "Noyau Windows", "Núcleo de Windows", "Kernel di Windows", "Núcleo do Windows", "Ядро Windows";
    ProgRegistry: "Registry", "Kayıt Defteri", "Registrierung", "Registre", "Registro", "Registro di sistema", "Registro", "Реестр";
    ProgMemoryCompression: "Memory compression", "Bellek sıkıştırma", "Speicherkomprimierung", "Compression de la mémoire", "Compresión de memoria", "Compressione della memoria", "Compactação de memória", "Сжатие памяти";
    ProgAuthentication: "Authentication (LSASS)", "Kimlik doğrulama (LSASS)", "Authentifizierung (LSASS)", "Authentification (LSASS)", "Autenticación (LSASS)", "Autenticazione (LSASS)", "Autenticação (LSASS)", "Проверка подлинности (LSASS)";
    ProgServiceControl: "Service control manager", "Hizmet denetçisi", "Dienststeuerungs-Manager", "Gestionnaire de contrôle des services", "Administrador de control de servicios", "Gestione controllo servizi", "Gerenciador de controle de serviços", "Диспетчер управления службами";
    ProgSubsystem: "Windows subsystem", "Windows alt sistemi", "Windows-Subsystem", "Sous-système Windows", "Subsistema de Windows", "Sottosistema Windows", "Subsistema do Windows", "Подсистема Windows";
    ProgLogon: "Windows logon", "Oturum açma", "Windows-Anmeldung", "Ouverture de session Windows", "Inicio de sesión de Windows", "Accesso a Windows", "Logon do Windows", "Вход в Windows";
    ProgAudioEngine: "Audio engine", "Ses motoru", "Audiomodul", "Moteur audio", "Motor de audio", "Motore audio", "Mecanismo de áudio", "Звуковой движок";
    ProgSearch: "Windows Search", "Windows Arama", "Windows-Suche", "Recherche Windows", "Búsqueda de Windows", "Ricerca di Windows", "Pesquisa do Windows", "Поиск Windows";
    ProgTaskManager: "Task Manager", "Görev Yöneticisi", "Task-Manager", "Gestionnaire des tâches", "Administrador de tareas", "Gestione attività", "Gerenciador de Tarefas", "Диспетчер задач";
    ProgCommandPrompt: "Command Prompt", "Komut İstemi", "Eingabeaufforderung", "Invite de commandes", "Símbolo del sistema", "Prompt dei comandi", "Prompt de Comando", "Командная строка";
    ProgConsoleHost: "Console host", "Konsol penceresi", "Konsolenfensterhost", "Hôte de la console", "Host de ventana de consola", "Host finestra console", "Host da Janela do Console", "Узел окна консоли";
    ProgVirtualMachine: "Virtual machine (WSL)", "Sanal makine (WSL)", "Virtuelle Maschine (WSL)", "Machine virtuelle (WSL)", "Máquina virtual (WSL)", "Macchina virtuale (WSL)", "Máquina virtual (WSL)", "Виртуальная машина (WSL)";
    ProgNotepad: "Notepad", "Not Defteri", "Editor", "Bloc-notes", "Bloc de notas", "Blocco note", "Bloco de Notas", "Блокнот";
    ProgThisApp: "PC Aquarium (this app)", "PC Aquarium (bu uygulama)", "PC Aquarium (diese App)", "PC Aquarium (cette application)", "PC Aquarium (esta aplicación)", "PC Aquarium (questa app)", "PC Aquarium (este aplicativo)", "PC Aquarium (это приложение)";
}

/// Metnin verilen dildeki karşılığı.
pub fn in_lang(msg: Msg, lang: Lang) -> &'static str {
    TABLE[msg as usize][lang.index()]
}

/// Metnin geçerli dildeki karşılığı.
pub fn text(msg: Msg) -> &'static str {
    in_lang(msg, current())
}

/// Ülke adları: (kod, [İngilizce, Türkçe, Almanca, Fransızca, İspanyolca, İtalyanca, Portekizce, Rusça]).
const COUNTRIES: &[(&str, [&str; COUNT])] = &[
    ("US", ["United States", "ABD", "USA", "États-Unis", "Estados Unidos", "Stati Uniti", "Estados Unidos", "США"]),
    ("TR", ["Türkiye", "Türkiye", "Türkei", "Turquie", "Turquía", "Turchia", "Turquia", "Турция"]),
    ("DE", ["Germany", "Almanya", "Deutschland", "Allemagne", "Alemania", "Germania", "Alemanha", "Германия"]),
    ("NL", ["Netherlands", "Hollanda", "Niederlande", "Pays-Bas", "Países Bajos", "Paesi Bassi", "Países Baixos", "Нидерланды"]),
    ("GB", ["United Kingdom", "Birleşik Krallık", "Vereinigtes Königreich", "Royaume-Uni", "Reino Unido", "Regno Unito", "Reino Unido", "Великобритания"]),
    ("FR", ["France", "Fransa", "Frankreich", "France", "Francia", "Francia", "França", "Франция"]),
    ("IE", ["Ireland", "İrlanda", "Irland", "Irlande", "Irlanda", "Irlanda", "Irlanda", "Ирландия"]),
    ("SG", ["Singapore", "Singapur", "Singapur", "Singapour", "Singapur", "Singapore", "Singapura", "Сингапур"]),
    ("JP", ["Japan", "Japonya", "Japan", "Japon", "Japón", "Giappone", "Japão", "Япония"]),
    ("RU", ["Russia", "Rusya", "Russland", "Russie", "Rusia", "Russia", "Rússia", "Россия"]),
    ("CN", ["China", "Çin", "China", "Chine", "China", "Cina", "China", "Китай"]),
    ("KR", ["South Korea", "Güney Kore", "Südkorea", "Corée du Sud", "Corea del Sur", "Corea del Sud", "Coreia do Sul", "Южная Корея"]),
    ("IN", ["India", "Hindistan", "Indien", "Inde", "India", "India", "Índia", "Индия"]),
    ("BR", ["Brazil", "Brezilya", "Brasilien", "Brésil", "Brasil", "Brasile", "Brasil", "Бразилия"]),
    ("CA", ["Canada", "Kanada", "Kanada", "Canada", "Canadá", "Canada", "Canadá", "Канада"]),
    ("AU", ["Australia", "Avustralya", "Australien", "Australie", "Australia", "Australia", "Austrália", "Австралия"]),
    ("IT", ["Italy", "İtalya", "Italien", "Italie", "Italia", "Italia", "Itália", "Италия"]),
    ("ES", ["Spain", "İspanya", "Spanien", "Espagne", "España", "Spagna", "Espanha", "Испания"]),
    ("SE", ["Sweden", "İsveç", "Schweden", "Suède", "Suecia", "Svezia", "Suécia", "Швеция"]),
    ("CH", ["Switzerland", "İsviçre", "Schweiz", "Suisse", "Suiza", "Svizzera", "Suíça", "Швейцария"]),
    ("PL", ["Poland", "Polonya", "Polen", "Pologne", "Polonia", "Polonia", "Polônia", "Польша"]),
    ("FI", ["Finland", "Finlandiya", "Finnland", "Finlande", "Finlandia", "Finlandia", "Finlândia", "Финляндия"]),
    ("NO", ["Norway", "Norveç", "Norwegen", "Norvège", "Noruega", "Norvegia", "Noruega", "Норвегия"]),
    ("DK", ["Denmark", "Danimarka", "Dänemark", "Danemark", "Dinamarca", "Danimarca", "Dinamarca", "Дания"]),
    ("BE", ["Belgium", "Belçika", "Belgien", "Belgique", "Bélgica", "Belgio", "Bélgica", "Бельгия"]),
    ("AT", ["Austria", "Avusturya", "Österreich", "Autriche", "Austria", "Austria", "Áustria", "Австрия"]),
    ("UA", ["Ukraine", "Ukrayna", "Ukraine", "Ukraine", "Ucrania", "Ucraina", "Ucrânia", "Украина"]),
    ("CZ", ["Czechia", "Çekya", "Tschechien", "Tchéquie", "Chequia", "Cechia", "Tchéquia", "Чехия"]),
    ("RO", ["Romania", "Romanya", "Rumänien", "Roumanie", "Rumanía", "Romania", "Romênia", "Румыния"]),
    ("BG", ["Bulgaria", "Bulgaristan", "Bulgarien", "Bulgarie", "Bulgaria", "Bulgaria", "Bulgária", "Болгария"]),
    ("GR", ["Greece", "Yunanistan", "Griechenland", "Grèce", "Grecia", "Grecia", "Grécia", "Греция"]),
    ("HU", ["Hungary", "Macaristan", "Ungarn", "Hongrie", "Hungría", "Ungheria", "Hungria", "Венгрия"]),
    ("PT", ["Portugal", "Portekiz", "Portugal", "Portugal", "Portugal", "Portogallo", "Portugal", "Португалия"]),
    ("LU", ["Luxembourg", "Lüksemburg", "Luxemburg", "Luxembourg", "Luxemburgo", "Lussemburgo", "Luxemburgo", "Люксембург"]),
    ("IL", ["Israel", "İsrail", "Israel", "Israël", "Israel", "Israele", "Israel", "Израиль"]),
    ("AE", ["UAE", "BAE", "VAE", "EAU", "EAU", "EAU", "EAU", "ОАЭ"]),
    ("SA", ["Saudi Arabia", "Suudi Arabistan", "Saudi-Arabien", "Arabie saoudite", "Arabia Saudí", "Arabia Saudita", "Arábia Saudita", "Саудовская Аравия"]),
    ("EG", ["Egypt", "Mısır", "Ägypten", "Égypte", "Egipto", "Egitto", "Egito", "Египет"]),
    ("ZA", ["South Africa", "Güney Afrika", "Südafrika", "Afrique du Sud", "Sudáfrica", "Sudafrica", "África do Sul", "ЮАР"]),
    ("MX", ["Mexico", "Meksika", "Mexiko", "Mexique", "México", "Messico", "México", "Мексика"]),
    ("AR", ["Argentina", "Arjantin", "Argentinien", "Argentine", "Argentina", "Argentina", "Argentina", "Аргентина"]),
    ("CL", ["Chile", "Şili", "Chile", "Chili", "Chile", "Cile", "Chile", "Чили"]),
    ("CO", ["Colombia", "Kolombiya", "Kolumbien", "Colombie", "Colombia", "Colombia", "Colômbia", "Колумбия"]),
    ("PE", ["Peru", "Peru", "Peru", "Pérou", "Perú", "Perù", "Peru", "Перу"]),
    ("ID", ["Indonesia", "Endonezya", "Indonesien", "Indonésie", "Indonesia", "Indonesia", "Indonésia", "Индонезия"]),
    ("MY", ["Malaysia", "Malezya", "Malaysia", "Malaisie", "Malasia", "Malaysia", "Malásia", "Малайзия"]),
    ("TH", ["Thailand", "Tayland", "Thailand", "Thaïlande", "Tailandia", "Thailandia", "Tailândia", "Таиланд"]),
    ("VN", ["Vietnam", "Vietnam", "Vietnam", "Viêt Nam", "Vietnam", "Vietnam", "Vietnã", "Вьетнам"]),
    ("PH", ["Philippines", "Filipinler", "Philippinen", "Philippines", "Filipinas", "Filippine", "Filipinas", "Филиппины"]),
    ("HK", ["Hong Kong", "Hong Kong", "Hongkong", "Hong Kong", "Hong Kong", "Hong Kong", "Hong Kong", "Гонконг"]),
    ("TW", ["Taiwan", "Tayvan", "Taiwan", "Taïwan", "Taiwán", "Taiwan", "Taiwan", "Тайвань"]),
    ("NZ", ["New Zealand", "Yeni Zelanda", "Neuseeland", "Nouvelle-Zélande", "Nueva Zelanda", "Nuova Zelanda", "Nova Zelândia", "Новая Зеландия"]),
    ("EE", ["Estonia", "Estonya", "Estland", "Estonie", "Estonia", "Estonia", "Estônia", "Эстония"]),
    ("LV", ["Latvia", "Letonya", "Lettland", "Lettonie", "Letonia", "Lettonia", "Letônia", "Латвия"]),
    ("LT", ["Lithuania", "Litvanya", "Litauen", "Lituanie", "Lituania", "Lituania", "Lituânia", "Литва"]),
    ("IS", ["Iceland", "İzlanda", "Island", "Islande", "Islandia", "Islanda", "Islândia", "Исландия"]),
    ("AZ", ["Azerbaijan", "Azerbaycan", "Aserbaidschan", "Azerbaïdjan", "Azerbaiyán", "Azerbaigian", "Azerbaijão", "Азербайджан"]),
    ("GE", ["Georgia", "Gürcistan", "Georgien", "Géorgie", "Georgia", "Georgia", "Geórgia", "Грузия"]),
    ("AM", ["Armenia", "Ermenistan", "Armenien", "Arménie", "Armenia", "Armenia", "Armênia", "Армения"]),
    ("KZ", ["Kazakhstan", "Kazakistan", "Kasachstan", "Kazakhstan", "Kazajistán", "Kazakistan", "Cazaquistão", "Казахстан"]),
    ("IR", ["Iran", "İran", "Iran", "Iran", "Irán", "Iran", "Irã", "Иран"]),
    ("IQ", ["Iraq", "Irak", "Irak", "Irak", "Irak", "Iraq", "Iraque", "Ирак"]),
    ("PK", ["Pakistan", "Pakistan", "Pakistan", "Pakistan", "Pakistán", "Pakistan", "Paquistão", "Пакистан"]),
    ("BD", ["Bangladesh", "Bangladeş", "Bangladesch", "Bangladesh", "Bangladés", "Bangladesh", "Bangladesh", "Бангладеш"]),
    ("NG", ["Nigeria", "Nijerya", "Nigeria", "Nigeria", "Nigeria", "Nigeria", "Nigéria", "Нигерия"]),
    ("KE", ["Kenya", "Kenya", "Kenia", "Kenya", "Kenia", "Kenya", "Quênia", "Кения"]),
    ("MA", ["Morocco", "Fas", "Marokko", "Maroc", "Marruecos", "Marocco", "Marrocos", "Марокко"]),
    ("RS", ["Serbia", "Sırbistan", "Serbien", "Serbie", "Serbia", "Serbia", "Sérvia", "Сербия"]),
    ("HR", ["Croatia", "Hırvatistan", "Kroatien", "Croatie", "Croacia", "Croazia", "Croácia", "Хорватия"]),
    ("SK", ["Slovakia", "Slovakya", "Slowakei", "Slovaquie", "Eslovaquia", "Slovacchia", "Eslováquia", "Словакия"]),
    ("SI", ["Slovenia", "Slovenya", "Slowenien", "Slovénie", "Eslovenia", "Slovenia", "Eslovênia", "Словения"]),
    ("CY", ["Cyprus", "Kıbrıs", "Zypern", "Chypre", "Chipre", "Cipro", "Chipre", "Кипр"]),
    ("BY", ["Belarus", "Belarus", "Belarus", "Biélorussie", "Bielorrusia", "Bielorussia", "Bielorrússia", "Беларусь"]),
    ("QA", ["Qatar", "Katar", "Katar", "Qatar", "Catar", "Qatar", "Catar", "Катар"]),
    // Yerel ağ için ayrılmış kod (bkz. `sys::CC_LAN`).
    ("LN", ["Local network", "Yerel ağ", "Lokales Netzwerk", "Réseau local", "Red local", "Rete locale", "Rede local", "Локальная сеть"]),
];

/// Ülkenin adı; listede yoksa iki harfli kodu.
pub fn country_name(code: u16, lang: Lang) -> String {
    if code == 0 {
        return in_lang(Msg::UnknownCountry, lang).to_string();
    }
    let letters = [(code >> 8) as u8, (code & 255) as u8];
    match COUNTRIES.iter().find(|(c, _)| c.as_bytes() == letters) {
        Some((_, names)) => names[lang.index()].to_string(),
        None => String::from_utf8_lossy(&letters).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holes(s: &str) -> usize {
        s.matches("{}").count()
    }

    #[test]
    fn every_text_exists_in_every_language() {
        assert_eq!(TABLE.len(), KEYS.len());
        for (row, key) in TABLE.iter().zip(KEYS) {
            for lang in ALL {
                let t = row[lang.index()];
                assert!(!t.trim().is_empty(), "{key}: {lang:?} çevirisi boş");
                assert_eq!(t, t.trim(), "{key}: {lang:?} çevirisinin başında ya da sonunda boşluk var");
                // Yer tutucular her dilde aynı sayıda olmalı; yoksa bir değer yazılmadan kalır.
                assert_eq!(holes(t), holes(row[0]), "{key}: {lang:?} çevirisinde yer tutucu sayısı farklı");
                assert!(!t.contains('{') || holes(t) > 0, "{key}: {lang:?} çevirisinde bozuk yer tutucu");
            }
        }
    }

    #[test]
    fn countries_are_named_in_every_language() {
        for (code, names) in COUNTRIES {
            assert_eq!(code.len(), 2);
            for lang in ALL {
                assert!(!names[lang.index()].trim().is_empty(), "{code}: {lang:?} adı boş");
            }
        }
        // Kodlar yinelenmez.
        let mut codes: Vec<&str> = COUNTRIES.iter().map(|c| c.0).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), COUNTRIES.len());
        let de = (b'D' as u16) << 8 | b'E' as u16;
        assert_eq!(country_name(de, Lang::Tr), "Almanya");
        assert_eq!(country_name(de, Lang::En), "Germany");
        assert_eq!(country_name(de, Lang::De), "Deutschland");
        assert_eq!(country_name(de, Lang::Ru), "Германия");
        // Listede olmayan ülke kodu olduğu gibi yazılır; bilinmeyen adres ayrı bir metindir.
        assert_eq!(country_name((b'X' as u16) << 8 | b'Q' as u16, Lang::Fr), "XQ");
        assert_eq!(country_name(0, Lang::Es), "Desconocido");
    }

    #[test]
    fn codes_and_windows_language_numbers_map_to_languages() {
        for lang in ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
            assert_eq!(choice_from_code(lang.index() as u8 + 1), Some(lang));
            assert!(!lang.native_name().is_empty());
        }
        assert_eq!(Lang::from_code(" DE "), Some(Lang::De));
        assert_eq!(Lang::from_code("xx"), None);
        assert_eq!(choice_from_code(0), None);
        assert_eq!(choice_from_code(99), None);
        // Windows dil numaraları: alt 10 bit dili, üstü bölgeyi verir (0x0407 Almanca-Almanya,
        // 0x0C07 Almanca-Avusturya, 0x0416 Portekizce-Brezilya, 0x0816 Portekizce-Portekiz).
        assert_eq!(Lang::from_windows(0x041f), Some(Lang::Tr));
        assert_eq!(Lang::from_windows(0x0407), Some(Lang::De));
        assert_eq!(Lang::from_windows(0x0c07), Some(Lang::De));
        assert_eq!(Lang::from_windows(0x040c), Some(Lang::Fr));
        assert_eq!(Lang::from_windows(0x0c0a), Some(Lang::Es));
        assert_eq!(Lang::from_windows(0x0410), Some(Lang::It));
        assert_eq!(Lang::from_windows(0x0416), Some(Lang::Pt));
        assert_eq!(Lang::from_windows(0x0816), Some(Lang::Pt));
        assert_eq!(Lang::from_windows(0x0419), Some(Lang::Ru));
        assert_eq!(Lang::from_windows(0x0809), Some(Lang::En));
        // Desteklenmeyen dil (Japonca): seçim yapılmaz, çağıran İngilizceye döner.
        assert_eq!(Lang::from_windows(0x0411), None);
        // Tuşla dolaşınca bütün diller sırayla gelir ve başa dönülür.
        let mut seen = vec![Lang::En];
        while seen.len() < COUNT {
            seen.push(seen.last().unwrap().next());
        }
        assert_eq!(seen, ALL.to_vec());
        assert_eq!(Lang::Ru.next(), Lang::En);
    }

    #[test]
    fn placeholders_are_filled_in_order() {
        assert_eq!(fill("{} joined the tank", &["Paint"]), "Paint joined the tank");
        assert_eq!(fill(in_lang(Msg::ScreenNumberSide, Lang::Tr), &["2", "sağda", "1920×1080"]), "2. ekran, sağda (1920×1080)");
        assert_eq!(fill(in_lang(Msg::StatsLine, Lang::Ru), &["250", "104", "134"]), "Процессы: 250  ·  Рыбы: 104  ·  Соединения: 134");
        // Eksik değer boş kalır, fazlası yok sayılır; yer tutucu olmayan metin değişmez.
        assert_eq!(fill("{} / {}", &["1"]), "1 / ");
        assert_eq!(fill("Quit", &["x"]), "Quit");
    }

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(number(Lang::En, 2.7, 2), "2.70");
        assert_eq!(number(Lang::Tr, 2.7, 2), "2,70");
        assert_eq!(number(Lang::De, 24.25, 1), "24,2");
        assert_eq!(percent(Lang::En, 42.0), "42%");
        assert_eq!(percent(Lang::Tr, 42.0), "%42");
        assert_eq!(percent(Lang::Fr, 5.94), "5,9%");
        assert_eq!(percent(Lang::Ru, 70.0), "70%");
    }

    #[test]
    fn a_chosen_language_overrides_windows_and_can_be_released() {
        // Genel durumu değiştiren tek sınama budur; ötekiler dili açıkça verir.
        set(Some(Lang::De));
        assert_eq!((choice(), current(), choice_code()), (Some(Lang::De), Lang::De, 3));
        assert_eq!(text(Msg::MenuQuit), "Beenden");
        set(Some(Lang::Tr));
        assert_eq!(text(Msg::Memory), "Bellek");
        // Seçim bırakılınca yeniden Windows'un dili geçerli olur.
        set(None);
        assert_eq!((choice(), choice_code()), (None, 0));
        assert_eq!(current(), system());
    }
}
