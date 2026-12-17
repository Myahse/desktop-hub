#[cfg(windows)]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt as _;
#[tauri::command]

pub fn voice_is_available() -> bool {

    #[cfg(windows)]

    {

        return win::probe();

    }

    #[cfg(not(windows))]

    {

        false

    }

}



#[tauri::command]

pub async fn voice_listen_once(timeout_secs: u32) -> Result<String, String> {

    let timeout = timeout_secs.clamp(5, 20);

    #[cfg(windows)]

    {

        tauri::async_runtime::spawn_blocking(move || win::listen(timeout))

            .await

            .map_err(|e| format!("Voice task failed: {e}"))?

    }

    #[cfg(not(windows))]

    {

        let _ = timeout;

        Err("Voice commands are only supported on Windows".into())

    }

}



#[cfg(windows)]

mod win {

    use std::process::Command;

    use std::sync::mpsc;

    use std::thread;

    use std::time::Duration;

    use windows::core::HSTRING;

    use windows::Media::SpeechRecognition::{

        SpeechRecognitionResultStatus, SpeechRecognitionScenario, SpeechRecognizer,

        SpeechRecognitionTopicConstraint,

    };

    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_SINGLETHREADED};



    pub fn probe() -> bool {

        SpeechRecognizer::new().is_ok() || system_speech_probe()

    }



    pub fn listen(timeout_secs: u32) -> Result<String, String> {

        crate::native::set_voice_listening_hint(true);

        let result = listen_impl(timeout_secs);

        crate::native::set_voice_listening_hint(false);

        result

    }



    fn listen_impl(timeout_secs: u32) -> Result<String, String> {

        let (tx, rx) = mpsc::sync_channel::<Result<String, String>>(1);

        thread::Builder::new()

            .name("voice-sta".into())

            .spawn(move || {

                let result = listen_on_sta_thread(timeout_secs);

                let _ = tx.send(result);

            })

            .map_err(|e| format!("Could not start voice thread: {e}"))?;



        match rx.recv_timeout(Duration::from_secs(timeout_secs as u64 + 8)) {

            Ok(result) => result,

            Err(_) => Err(

                "Speech timed out. Check Settings → Privacy → Microphone for Desktop Hub.".into(),

            ),

        }

    }



    fn listen_on_sta_thread(timeout_secs: u32) -> Result<String, String> {

        unsafe {

            let _ = RoInitialize(RO_INIT_SINGLETHREADED);

        }



        match listen_winrt() {

            Ok(text) => Ok(text),

            Err(winrt_err) => listen_system_speech(timeout_secs).map_err(|fallback_err| {

                format!("{winrt_err} Fallback also failed: {fallback_err}")

            }),

        }

    }



    fn listen_winrt() -> Result<String, String> {

        let recognizer =

            SpeechRecognizer::new().map_err(|e| format!("Speech engine unavailable: {e}"))?;



        let dictation = SpeechRecognitionTopicConstraint::Create(

            SpeechRecognitionScenario::Dictation,

            &HSTRING::from("desktop commands"),

        )

        .map_err(|e| format!("Could not create dictation grammar: {e}"))?;



        let constraints = recognizer

            .Constraints()

            .map_err(|e| format!("Speech constraints failed: {e}"))?;

        constraints

            .Append(&dictation)

            .map_err(|e| format!("Could not attach dictation grammar: {e}"))?;



        let compile = recognizer

            .CompileConstraintsAsync()

            .map_err(|e| format!("Compile failed to start: {e}"))?

            .get()

            .map_err(|e| format!("Compile failed: {e}"))?;



        if compile

            .Status()

            .map_err(|e| format!("Compile status failed: {e}"))?

            != SpeechRecognitionResultStatus::Success

        {

            return Err(

                "Speech grammar failed. Enable Settings → Privacy → Speech (online speech recognition)."

                    .into(),

            );

        }



        let result = recognizer

            .RecognizeAsync()

            .map_err(|e| format!("Listen failed to start: {e}"))?

            .get()

            .map_err(|e| format!("Listen failed: {e}"))?;



        let status = result
            .Status()
            .map_err(|e| format!("Result status failed: {e}"))?;
        let text = result
            .Text()
            .map(|value| value.to_string())
            .unwrap_or_default();
        map_recognition_result(status, text)

    }



    fn map_recognition_result(

        status: SpeechRecognitionResultStatus,

        text: String,

    ) -> Result<String, String> {

        match status {

            SpeechRecognitionResultStatus::Success => {

                if text.trim().is_empty() {

                    Err(empty_speech_help())

                } else {

                    Ok(text.trim().to_string())

                }

            }

            SpeechRecognitionResultStatus::TimeoutExceeded => Err(empty_speech_help()),

            SpeechRecognitionResultStatus::UserCanceled => Err(

                "Speech interrupted. Click the mic once and speak when you see Listening.".into(),

            ),

            other => Err(format!(

                "Speech failed ({other:?}). Allow Desktop Hub under Settings → Privacy → Microphone."

            )),

        }

    }



    fn system_speech_probe() -> bool {

        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("powershell"), 0x0800_0000)

            .args([

                "-NoProfile",

                "-NonInteractive",

                "-STA",

                "-Command",

                "Add-Type -AssemblyName System.Speech; 'ok'",

            ])

            .output();

        output.map(|o| o.status.success()).unwrap_or(false)

    }



    fn listen_system_speech(timeout_secs: u32) -> Result<String, String> {

        let script = format!(

            r#"

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Speech

$engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine

$engine.SetInputToDefaultAudioDevice()

$engine.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))

$result = $engine.Recognize([TimeSpan]::FromSeconds({timeout_secs}))

if ($null -eq $result -or [string]::IsNullOrWhiteSpace($result.Text)) {{ exit 2 }}

$result.Text.Trim()

"#

        );



        let output = std::os::windows::process::CommandExt::creation_flags(&mut Command::new("powershell"), 0x0800_0000)

            .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", &script])

            .output()

            .map_err(|e| format!("System.Speech failed to start: {e}"))?;



        if output.status.code() == Some(2) {

            return Err(empty_speech_help());

        }

        if !output.status.success() {

            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

            let detail = if stderr.is_empty() {

                "System.Speech could not access the microphone".into()

            } else {

                stderr

            };

            return Err(detail);

        }



        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();

        if text.is_empty() {

            Err(empty_speech_help())

        } else {

            Ok(text)

        }

    }



    fn empty_speech_help() -> String {

        "No speech heard. Allow microphone for Desktop Hub (and Windows PowerShell) under Settings → Privacy → Microphone, then speak after you see Listening.".into()

    }

}


