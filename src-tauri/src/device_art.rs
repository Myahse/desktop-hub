//! What your wireless devices look like: AirPods as AirPods, a controller as that controller.
//! Each has a picture of a 3D model of our own; you can put your own picture instead.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum Look {
    /// AirPods with the long stem (1st and 2nd)
    Pods,
    /// the short stem, no tips (3rd, 4)
    PodsShort,
    PodsPro,
    PodsMax,
    /// Galaxy Buds and the like
    Buds,
    /// oraimo's, with their round metal case
    SpaceBuds,
    Headphones,
    BoomPop,
    BoomPopPro,
    Speaker,
    Xbox,
    PlayStation,
    /// PlayStation 4's
    PlayStationOld,
    SwitchPro,
    JoyCon,
    Pad,
    Mouse,
    Keyboard,
    /// AULA F75 and the like: a knob and a little screen
    KnobKeyboard,
    Phone,
    Pen,
    Watch,
    Other,
}

use Look::*;

impl Look {
    /// Two things: the earbuds, and the case they live in.
    pub fn has_case(self) -> bool {
        matches!(self, Pods | PodsShort | PodsPro | Buds | SpaceBuds)
    }

    pub fn is_pad(self) -> bool {
        matches!(self, Xbox | PlayStation | PlayStationOld | SwitchPro | JoyCon | Pad)
    }
}

/// What the device is, by its maker and model number.
pub fn by_number(made: Option<(u16, u16)>) -> Option<Look> {
    Some(match made? {
        (0x004C | 0x05AC, m) => match m {
            0x2002 | 0x200F => Pods,
            0x2013 | 0x2019 | 0x201B => PodsShort,
            0x200E | 0x2014 | 0x2024 => PodsPro,
            0x200A | 0x201F => PodsMax,
            _ => return None,
        },
        (0x054C, 0x05C4 | 0x09CC) => PlayStationOld,
        (0x054C, 0x0CE6 | 0x0DF2) => PlayStation,
        (0x057E, 0x2009) => SwitchPro,
        (0x057E, 0x2006 | 0x2007) => JoyCon,
        (0x045E, 0x02E0 | 0x02FD | 0x0B05 | 0x0B0C | 0x0B12 | 0x0B13 | 0x0B20 | 0x0B21 | 0x0B22) => Xbox,
        _ => return None,
    })
}

/// What the device is, by its name; `sort` is what it says about itself ("headphones",
/// "speaker", "earbuds", "pad", "mouse", "keyboard", "pen", "phone", "watch" or "").
pub fn look(name: &str, sort: &str) -> Look {
    let l = name.to_lowercase();
    let has = |v: &[&str]| v.iter().any(|w| l.contains(w));
    let word = |v: &[&str]| l.split(|c: char| !c.is_alphanumeric()).any(|x| v.contains(&x));
    if has(&["airpods"]) {
        // (not the Max or the Pro of somebody's name)
        return if has(&["airpods max"]) {
            PodsMax
        } else if has(&["airpods pro"]) {
            PodsPro
        } else if has(&["3rd", "airpods 3", "airpods 4"]) {
            PodsShort
        } else {
            Pods
        };
    }
    if has(&["spacebuds", "space buds"]) {
        return SpaceBuds;
    }
    if has(&["boompop"]) {
        return if has(&["pro"]) { BoomPopPro } else { BoomPop };
    }
    if has(&["aula", "f75"]) {
        return KnobKeyboard;
    }
    if has(&["joy-con", "joycon"]) {
        return JoyCon;
    }
    if has(&["dualsense", "ps5"]) {
        return PlayStation;
    }
    if has(&["dualshock", "ps4", "playstation"]) || l.trim() == "wireless controller" {
        return PlayStationOld;
    }
    if has(&["xbox"]) && !has(&["headset"]) {
        return Xbox;
    }
    if l.trim() == "pro controller" || has(&["nintendo", "switch pro"]) {
        return SwitchPro;
    }
    if has(&["controller", "gamepad", "8bitdo", "joystick", "manette"]) {
        return Pad;
    }
    if has(&["keyboard", "clavier", "keychron"]) || word(&["keys"]) {
        return Keyboard;
    }
    if has(&["mouse", "souris", "mx master", "mx anywhere", "trackpad", "trackball"]) {
        return Mouse;
    }
    if has(&["buds", "earbud", "earphone", "wf-", "earfun", "tws", "true wireless", "freebuds", "liberty", "nothing ear", "pods", "beats fit", "powerbeats", "beats flex", "écouteurs", "ecouteurs"]) {
        return Buds;
    }
    if has(&["speaker", "enceinte", "soundbar", "boombox", "soundlink", "megaboom", "sonos", "homepod", "jbl flip", "jbl charge", "jbl go", "jbl xtreme", "beats pill"]) || (sort == "speaker" && !has(&["headphone", "headset"])) {
        return Speaker;
    }
    if has(&["headphone", "headset", "casque", "wh-", "quietcomfort", "momentum", "arctis", "beats", "airpods max"]) {
        return Headphones;
    }
    if word(&["pen", "stylus", "pencil", "stylet"]) {
        return Pen;
    }
    if has(&["watch", "montre"]) || word(&["band"]) {
        return Watch;
    }
    if has(&["iphone", "phone", "galaxy s", "galaxy z", "galaxy a", "pixel", "redmi", "oneplus"]) {
        return Phone;
    }
    match sort {
        "headphones" => Headphones,
        "speaker" => Speaker,
        "earbuds" => Buds,
        "pad" => Pad,
        "mouse" => Mouse,
        "keyboard" => Keyboard,
        "pen" => Pen,
        "phone" => Phone,
        "watch" => Watch,
        _ => Other,
    }
}

/// Its picture: a 3D model of our own, made with docs/device-models (288 × 288, see-through).
fn made(look: Look, case: bool) -> &'static [u8] {
    macro_rules! pic {
        ($n:literal) => {
            include_bytes!(concat!("devices/", $n, ".png"))
        };
    }
    match (look, case) {
        (Pods, true) => pic!("case_tall"),
        (Buds, true) => pic!("case_dark"),
        (SpaceBuds, true) => pic!("case_round"),
        (_, true) => pic!("case_wide"),
        (Pods, _) => pic!("pods"),
        (PodsShort, _) => pic!("pods_short"),
        (PodsPro, _) => pic!("pods_pro"),
        (PodsMax, _) => pic!("pods_max"),
        (Buds, _) => pic!("buds"),
        (SpaceBuds, _) => pic!("spacebuds"),
        (Headphones, _) => pic!("headphones"),
        (BoomPop, _) => pic!("boompop"),
        (BoomPopPro, _) => pic!("boompop_pro"),
        (KnobKeyboard, _) => pic!("f75"),
        (Speaker, _) => pic!("speaker"),
        (Xbox, _) => pic!("xbox"),
        (PlayStation, _) => pic!("dualsense"),
        (PlayStationOld, _) => pic!("ps4"),
        (SwitchPro, _) => pic!("switch"),
        (JoyCon, _) => pic!("joycon"),
        (Pad, _) => pic!("pad"),
        (Mouse, _) => pic!("mouse"),
        (Keyboard, _) => pic!("keyboard"),
        (Phone, _) => pic!("phone"),
        (Pen, _) => pic!("pen"),
        (Watch, _) => pic!("watch"),
        (Other, _) => pic!("other"),
    }
}

/// Where your own pictures of devices go: "<part of its name>.png", and for the case of
/// earbuds "<part of its name> case.png". They stay on this PC.
fn own_folder() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("com.widgetdesktop.app").join("device-pictures"))
}

/// Which of `files` is meant for this device: the longest name that is part of its own.
fn own_file(files: &[String], name: &str, case: bool) -> Option<usize> {
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let name = plain(name);
    files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let (stem, end) = f.rsplit_once('.')?;
            if !matches!(end.to_lowercase().as_str(), "png" | "jpg" | "jpeg") {
                return None;
            }
            let stem = stem.to_lowercase();
            let (stem, of_case) = stem.strip_suffix(" case").map_or((stem.as_str(), false), |s| (s, true));
            let part = plain(stem);
            (of_case == case && part.len() >= 3 && name.contains(&part)).then_some((part.len(), i))
        })
        .max()
        .map(|m| m.1)
}

/// The picture to show for a device: yours, or ours.
pub fn picture(look: Look, name: &str, case: bool) -> std::borrow::Cow<'static, [u8]> {
    let own = own_folder().and_then(|dir| {
        let files: Vec<String> = std::fs::read_dir(&dir).ok()?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        let file = dir.join(&files[own_file(&files, name, case)?]);
        // (not a huge photo)
        (std::fs::metadata(&file).ok()?.len() < 12_000_000).then(|| std::fs::read(file).ok()).flatten()
    });
    own.map_or(std::borrow::Cow::Borrowed(made(look, case)), std::borrow::Cow::Owned)
}

#[cfg(test)]
pub const ALL: [Look; 23] = [SpaceBuds, BoomPop, BoomPopPro, KnobKeyboard, Pods, PodsShort, PodsPro, PodsMax, Buds, Headphones, Speaker, Xbox, PlayStation, PlayStationOld, SwitchPro, JoyCon, Pad, Mouse, Keyboard, Phone, Pen, Watch, Other];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_devices_by_name() {
        for (name, sort, want) in [
            ("Sam's AirPods Pro", "headphones", PodsPro),
            ("AirPods", "", Pods),
            ("AirPods (3rd gen)", "", PodsShort),
            ("AirPods Max", "", PodsMax),
            ("Galaxy Buds2 (1A2B)", "headphones", Buds),
            ("WH-1000XM5", "headphones", Headphones),
            ("WF-1000XM4", "headphones", Buds),
            ("JBL Flip 6", "speaker", Speaker),
            ("Xbox Wireless Controller", "pad", Xbox),
            ("Xbox controller 1", "", Xbox),
            ("DualSense Wireless Controller", "pad", PlayStation),
            ("Wireless Controller", "pad", PlayStationOld),
            ("Pro Controller", "pad", SwitchPro),
            ("Joy-Con (L)", "pad", JoyCon),
            ("8BitDo Ultimate", "pad", Pad),
            ("MX Master 3S", "mouse", Mouse),
            ("Magic Keyboard", "keyboard", Keyboard),
            ("Surface Pen", "pen", Pen),
            ("Galaxy S24", "phone", Phone),
            ("Galaxy Watch6", "", Watch),
            ("OpenRun by X", "headphones", Headphones),
            ("Thing", "", Other),
            ("oraimo SpaceBuds 2", "headphones", SpaceBuds),
            ("Casque (oraimo BoomPop Pro)", "", BoomPopPro),
            ("oraimo BoomPop N", "headphones", BoomPop),
            ("AULA F75Max-1", "", KnobKeyboard),
            ("Max's AirPods", "headphones", Pods),
            ("Beats Fit Pro", "headphones", Buds),
            ("Beats Pill", "speaker", Speaker),
            ("Beats Studio3", "headphones", Headphones),
            ("MOMENTUM True Wireless 3", "headphones", Buds),
            ("Over-Ear X", "headphones", Headphones),
            ("Écouteurs de Sam", "headphones", Buds),
            ("Manette sans fil", "", Pad),
            ("Logi M240", "mouse", Mouse),
        ] {
            assert_eq!(look(name, sort), want, "{name}");
        }
    }

    #[test]
    fn knows_devices_by_number() {
        assert_eq!(by_number(Some((0x054C, 0x0CE6))), Some(PlayStation));
        assert_eq!(by_number(Some((0x004C, 0x2014))), Some(PodsPro));
        // (a keyboard that borrows Apple's number)
        assert_eq!(by_number(Some((0x05AC, 0x024F))), None);
        assert_eq!(by_number(None), None);
    }

    #[test]
    fn finds_your_own_pictures() {
        let files: Vec<String> = ["airpods.png", "AirPods Pro.PNG", "airpods pro case.png", "notes.txt", "x.png"].map(String::from).into();
        assert_eq!(own_file(&files, "Sam's AirPods Pro", false), Some(1));
        assert_eq!(own_file(&files, "Sam's AirPods Pro", true), Some(2));
        assert_eq!(own_file(&files, "AirPods", false), Some(0));
        assert_eq!(own_file(&files, "AirPods", true), None);
        assert_eq!(own_file(&files, "Xbox notes", false), None);
    }

    /// Every drawing, big and as small as in a list (DEVICE_SHOTS: a folder).
    #[test]
    #[ignore]
    fn device_shots() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mut gfx = crate::native_bar::gfx::Gfx::apart().unwrap();
        let (w, h) = (1200u32, 1080u32);
        let mut n = 0;
        let pic = gfx
            .picture(w, h, |g, dc| {
                unsafe { dc.Clear(Some(&windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { r: 0.93, g: 0.94, b: 0.96, a: 1.0 })) };
                for (look, case) in ALL.iter().map(|l| (*l, false)).chain(ALL.iter().filter(|l| l.has_case()).map(|l| (*l, true))) {
                    let (x, y) = ((n % 7) as f32 * 170.0 + 10.0, (n / 7) as f32 * 215.0 + 10.0);
                    g.device(dc, look, "", case, x, y, 150.0, 1.0);
                    g.device(dc, look, "", case, x + 50.0, y + 160.0, 28.0, 1.0);
                    n += 1;
                }
            })
            .unwrap();
        let mut px = gfx.read_back(&pic).unwrap();
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        let dir = std::path::PathBuf::from(std::env::var("DEVICE_SHOTS").expect("a folder"));
        let mut enc = png::Encoder::new(std::fs::File::create(dir.join("devices.png")).unwrap(), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&px).unwrap();
    }
}
