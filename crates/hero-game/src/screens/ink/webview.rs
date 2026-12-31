//! WebView2 runs on the game's UI thread. Its callbacks only enqueue events:
//! never run a nested Windows message loop while miniquad is updating a frame.
use std::{path::PathBuf, sync::mpsc};
use webview2_com::{
    take_pwstr, CapturePreviewCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, ProcessFailedEventHandler,
    WebMessageReceivedEventHandler,
};
use windows::{
    core::{w, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        System::{
            Com::{
                CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, STGM_CREATE, STGM_WRITE,
            },
            Threading::GetCurrentThreadId,
        },
        UI::{
            Shell::SHCreateStreamOnFileEx,
            WindowsAndMessaging::{EnumThreadWindows, GetClassNameW, GetClientRect},
        },
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Keep the apartment alive even if Esc closes the scene before creation completes.
struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
thread_local! {
    static STA: Apartment = Apartment(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok());
}

fn game_window() -> Result<HWND> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let mut class = [0; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
        if class[..len] == *w!("MINIQUADAPP").as_wide() {
            // EnumThreadWindows calls synchronously, while the local handle is live.
            unsafe { *(data.0 as *mut HWND) = hwnd };
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut hwnd = HWND::default();
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(visit),
            LPARAM(&mut hwnd as *mut _ as isize),
        );
    }
    if hwnd.0.is_null() {
        return Err("未找到游戏主窗口".into());
    }
    Ok(hwnd)
}

enum Event {
    Environment(Option<ICoreWebView2Environment>),
    Controller(Option<ICoreWebView2Controller>),
    Message(String),
}

pub(super) struct View {
    parent: HWND,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    controller: Option<ICoreWebView2Controller>,
    bounds: RECT,
    page: HSTRING,
    script: HSTRING,
    status: i32,
}

impl View {
    pub fn open(page: &str, data: &str, gain: f32) -> Result<Self> {
        if !STA.with(|s| s.0) {
            return Err("无法在游戏线程初始化 WebView2".into());
        }
        let parent = game_window()?;
        let page = std::path::absolute(page)?;
        if !page.is_file() {
            return Err("缺少单挑页面".into());
        }
        let path = page
            .to_string_lossy()
            .replace('\\', "/")
            .replace('%', "%25")
            .replace('#', "%23");
        let preview = if std::env::var_os("SHIN_DEV_SMOKE").is_some() {
            "&preview"
        } else {
            ""
        };
        let script = HSTRING::from(std::fs::read_to_string(data)?);
        let profile = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("未找到本地应用目录")?)
            .join("EiketsudenReloaded")
            .join("Ink");
        let (tx, rx) = mpsc::channel();
        let sender = tx.clone();
        let handler =
            CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
                let _ = sender.send(Event::Environment(result.ok().and(env)));
                Ok(())
            }));
        unsafe {
            let options: ICoreWebView2EnvironmentOptions =
                CoreWebView2EnvironmentOptions::default().into();
            options
                .SetAdditionalBrowserArguments(w!("--autoplay-policy=no-user-gesture-required"))?;
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(profile.as_os_str()),
                &options,
                &handler,
            )?;
        }
        Ok(Self {
            parent,
            tx,
            rx,
            controller: None,
            bounds: RECT::default(),
            page: format!("file:///{path}?gain={gain}{preview}").into(),
            script,
            status: 1,
        })
    }

    fn attach(&mut self, controller: ICoreWebView2Controller) -> Result<()> {
        self.controller = Some(controller.clone());
        self.resize()?;
        unsafe {
            controller.SetIsVisible(false)?;
            let web = controller.CoreWebView2()?;
            let settings = web.Settings()?;
            settings.SetAreDefaultContextMenusEnabled(false)?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetIsZoomControlEnabled(false)?;
            settings.SetAreDevToolsEnabled(false)?;
            let mut token = 0;
            let tx = self.tx.clone();
            web.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut text = PWSTR::null();
                        args.TryGetWebMessageAsString(&mut text)?;
                        let _ = tx.send(Event::Message(take_pwstr(text)));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let tx = self.tx.clone();
            web.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    let mut ok = BOOL(0);
                    if let Some(args) = args {
                        args.IsSuccess(&mut ok)?;
                    }
                    if !ok.as_bool() {
                        let _ = tx.send(Event::Message("error:无法载入单挑页面".into()));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let tx = self.tx.clone();
            web.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                    let _ = tx.send(Event::Message("error:水墨绘图进程退出".into()));
                    Ok(())
                })),
                &mut token,
            )?;
            web.Navigate(&self.page)?;
        }
        Ok(())
    }

    fn resize(&mut self) -> Result<()> {
        if let Some(controller) = &self.controller {
            let mut rect = RECT::default();
            unsafe {
                GetClientRect(self.parent, &mut rect)?;
                if rect != self.bounds && rect.right > 0 && rect.bottom > 0 {
                    controller.SetBounds(rect)?;
                    self.bounds = rect;
                }
            }
        }
        Ok(())
    }

    pub fn poll(&mut self) -> Result<i32> {
        self.resize()?;
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Environment(env) => {
                    let tx = self.tx.clone();
                    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                        move |result, view| {
                            let _ = tx.send(Event::Controller(result.ok().and(view)));
                            Ok(())
                        },
                    ));
                    unsafe {
                        env.ok_or("无法启动 WebView2")?
                            .CreateCoreWebView2Controller(self.parent, &handler)?;
                    }
                }
                Event::Controller(view) => self.attach(view.ok_or("无法创建单挑视图")?)?,
                Event::Message(msg) => {
                    if std::env::var_os("SHIN_DEV_SMOKE").is_some() {
                        eprintln!("水墨事件 {msg}");
                    }
                    let controller = self.controller.as_ref().ok_or("单挑视图已关闭")?;
                    match msg.as_str() {
                        "ready" => unsafe {
                            controller
                                .CoreWebView2()?
                                .PostWebMessageAsJson(&self.script)?;
                        },
                        "entry" => {
                            unsafe {
                                controller.SetIsVisible(true)?;
                            }
                            self.status = 2;
                        }
                        "pause" if self.status == 2 => return Ok(4),
                        "skip" => return Ok(3),
                        s if s.starts_with("end:") => return Ok(3),
                        s if s.starts_with("error:") => return Err(msg.into()),
                        s if s.starts_with("shot:") => {
                            let _ = self.capture(&s[5..]);
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(self.status)
    }

    pub fn pause(&self) -> Result<()> {
        if let Some(controller) = &self.controller {
            unsafe {
                controller
                    .CoreWebView2()?
                    .PostWebMessageAsString(w!("pause"))?;
            }
        }
        Ok(())
    }

    // Macroquad's framebuffer does not contain the child window.
    fn capture(&self, name: &str) -> Result<()> {
        let Some(root) = std::env::var_os("SHIN_DEV_SMOKE") else {
            return Ok(());
        };
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        {
            return Ok(());
        }
        let path = PathBuf::from(root).join(format!("{name}.png"));
        unsafe {
            let stream = SHCreateStreamOnFileEx(
                &HSTRING::from(path.as_os_str()),
                (STGM_CREATE | STGM_WRITE).0,
                0,
                true,
                None,
            )?;
            self.controller
                .as_ref()
                .unwrap()
                .CoreWebView2()?
                .CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &CapturePreviewCompletedHandler::create(Box::new(|result| result)),
                )?;
        }
        Ok(())
    }
}

impl Drop for View {
    fn drop(&mut self) {
        if let Some(controller) = self.controller.take() {
            let _ = unsafe { controller.Close() };
        }
    }
}
