// 为工程里原有的启动脚本设置 Finder 图标。只写图标，保留脚本内容和权限。
ObjC.import("AppKit");
function run([png, launcher]) {
    const icon=$.NSImage.alloc.initWithContentsOfFile($(png));
    if (!icon || !icon.isValid || !$.NSWorkspace.sharedWorkspace.setIconForFileOptions(icon,$(launcher),0)) {
        throw new Error("未能设置游戏启动图标");
    }
}
