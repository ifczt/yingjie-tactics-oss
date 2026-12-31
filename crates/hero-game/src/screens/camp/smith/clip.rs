//! 铁匠动作逐帧读入。后台只处理图像字节，主线程复用一张纹理。
//! 关闭演出时丢弃接收端，预读线程随即退出，不把 228 张图留在全局纹理缓存中。
use crate::platform::DataRoot;
use macroquad::prelude::{FilterMode, Image, Texture2D};

pub(super) const FRAMES: usize = 228;
pub(super) const FIRST: &str = "smith/forge/000";
fn paths(root: &DataRoot, n: usize) -> Vec<String> {
    root.media_paths(&format!("gfx/smith/forge/{n:03}.png"))
}

type Decoded = Result<Image, String>;

fn decode(bytes: &[u8]) -> Decoded {
    let img = Image::from_file_with_format(bytes, Some(image::ImageFormat::WebP))
        .map_err(|e| e.to_string())?;
    if (img.width, img.height) != (1040, 832) {
        return Err(format!("帧尺寸异常 {} × {}", img.width, img.height));
    }
    Ok(img)
}

#[cfg(not(target_arch = "wasm32"))]
mod reader {
    use super::*;
    use crate::platform::memfs::{self, Lookup};
    use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};

    // 每条队列顺序解码 1、4、7……或 2、5、8……，不需要锁住渲染线程等待排序。
    const LANES: usize = 3;
    pub(super) struct Reader([Receiver<Decoded>; LANES]);
    impl Reader {
        pub(super) fn new(root: &DataRoot) -> Self {
            Self(std::array::from_fn(|lane| {
                let (tx, rx) = sync_channel(3);
                // 虚拟文件层由游戏线程持有，在交给工作线程前解析覆盖层和父包。
                let sources = (1 + lane..FRAMES)
                    .step_by(LANES)
                    .map(|n| {
                        paths(root, n)
                            .iter()
                            .map(|path| memfs::lookup(path))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let _ = std::thread::Builder::new()
                    .name(format!("smith-{lane}"))
                    .spawn(move || {
                        for paths in sources {
                            let bytes = paths.into_iter().find_map(|source| match source {
                                Lookup::Disk(path) => std::fs::read(path).ok(),
                                Lookup::Memory(data) => data,
                            });
                            let image = bytes
                                .ok_or_else(|| "文件缺失".to_owned())
                                .and_then(|b| decode(&b));
                            if tx.send(image).is_err() {
                                break;
                            }
                        }
                    });
                rx
            }))
        }
        pub(super) fn poll(&mut self, frame: usize) -> Option<Decoded> {
            match self.0[(frame - 1) % LANES].try_recv() {
                Ok(img) => Some(img),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("预读已中断".into())),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod reader {
    use super::*;
    use crate::assets::FirstOf;
    use std::collections::VecDeque;

    pub(super) struct Reader {
        requests: VecDeque<FirstOf>,
        ready: VecDeque<Option<Result<Vec<u8>, String>>>,
    }
    impl Reader {
        pub(super) fn new(root: &DataRoot) -> Self {
            Self {
                requests: (1..FRAMES).map(|n| FirstOf::new(paths(root, n))).collect(),
                ready: (1..FRAMES).map(|_| None).collect(),
            }
        }
        pub(super) fn poll(&mut self, _: usize) -> Option<Decoded> {
            for (request, slot) in self.requests.iter_mut().zip(&mut self.ready).take(8) {
                if slot.is_none() {
                    *slot = request.poll();
                }
            }
            let bytes = self.ready.front_mut()?.take()?;
            self.requests.pop_front();
            self.ready.pop_front();
            Some(bytes.and_then(|b| decode(&b)))
        }
    }
}

pub(super) struct Clip {
    reader: Option<reader::Reader>,
    pub(super) texture: Option<Texture2D>,
    index: usize,
}
impl Clip {
    pub(super) fn new(root: &DataRoot) -> Self {
        Self {
            reader: Some(reader::Reader::new(root)),
            texture: None,
            index: 0,
        }
    }
    pub(super) fn finish(&mut self) {
        self.reader = None;
        self.texture = None;
    }
    /// 只在新画面到达后推进时钟。单帧丢失时保留上一张，仍可跳过或返回。
    pub(super) fn advance(&mut self, want: usize) -> usize {
        let mut latest = None;
        while self.index < want.min(FRAMES - 1) {
            let next = self.index + 1;
            let Some(frame) = self.reader.as_mut().and_then(|reader| reader.poll(next)) else {
                break;
            };
            self.index = next;
            match frame {
                Ok(image) => latest = Some(image),
                Err(e) => eprintln!("铁匠动画第 {next} 帧无法加载，{e}"),
            }
        }
        if let Some(image) = latest {
            if let Some(tex) = &self.texture {
                tex.update(&image)
            } else {
                let tex = Texture2D::from_image(&image);
                tex.set_filter(FilterMode::Linear);
                self.texture = Some(tex)
            }
        }
        self.index
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn play_all_frames_in_order() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let root = DataRoot::from_dir(&dir, &[]);
        let mut input = reader::Reader::new(&root);
        let start = std::time::Instant::now();
        for n in 1..FRAMES {
            loop {
                if let Some(result) = input.poll(n) {
                    let image = result.unwrap();
                    assert_eq!(image.bytes.len(), 1040 * 832 * 4);
                    if matches!(n, 44 | 84 | 150 | 190 | 227) {
                        let src =
                            std::fs::read(dir.join(format!("gfx/smith/forge/{n:03}.png"))).unwrap();
                        assert_eq!(image.bytes, decode(&src).unwrap().bytes);
                    }
                    break;
                }
                assert!(start.elapsed().as_secs() < 60);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        println!("逐帧读取和校验耗时 {:.2?}", start.elapsed());
    }
    #[test]
    fn reject_invalid_frame() {
        assert!(decode(b"incomplete").is_err());
    }
}
