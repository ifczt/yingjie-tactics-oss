// 游戏主线程拥有视图，WebKit 只接收当前主线提供的本机离线数据。
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>

// miniquad 初始化后换用多分辨率应用图标，放大程序坞时仍使用原始高清版本。
void set_game_dock_icon(const unsigned char *bytes, size_t length) {
    @autoreleasepool {
        NSImage *image = [[NSImage alloc] initWithData:[NSData dataWithBytes:bytes length:length]];
        if (image.isValid) [NSApp setApplicationIconImage:image];
    }
}

@interface InkView : WKWebView
@end
@implementation InkView
- (NSView *)hitTest:(NSPoint)p { return nil; }
- (BOOL)acceptsFirstResponder { return NO; }
@end

@interface InkSession : NSObject <WKScriptMessageHandler, WKNavigationDelegate>
@property (strong) InkView *view;
@property (copy) NSString *command;
@property (assign) int state;
@property (assign) BOOL pending;
@property (assign) double lastPoll;
@property (assign) double lastLog;
@end
static InkSession *current;

@implementation InkSession
- (void)fail:(NSString *)message {
    if (self != current) return;
    fprintf(stderr, "单挑渲染错误 %s\n", message.UTF8String);
    self.state = -1;
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)webView {
    [self fail:@"系统结束了绘图进程"];
}
- (void)webView:(WKWebView *)webView didFailNavigation:(WKNavigation *)nav withError:(NSError *)error {
    [self fail:error.localizedDescription];
}
- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)nav withError:(NSError *)error {
    [self fail:error.localizedDescription];
}
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)msg {
    if (self != current || ![msg.body isKindOfClass:NSString.class]) return;
    NSString *s = msg.body;
    if ([s isEqualToString:@"ready"]) {
        [self.view evaluateJavaScript:self.command completionHandler:^(id value, NSError *error) {
            if (error) [self fail:error.localizedDescription];
        }];
    } else if ([s isEqualToString:@"entry"]) {
        self.state = 2;
        self.view.alphaValue = 1;
        fprintf(stderr,"水墨对阵亮相\n");
    } else if ([s hasPrefix:@"start:"]) {
        fprintf(stderr,"水墨单挑开演 %s 秒\n",[s substringFromIndex:6].UTF8String);
        self.state = 2;
        self.view.alphaValue = 1;
    } else if ([s hasPrefix:@"end:"]) {
        fprintf(stderr,"水墨单挑结束 %s\n",s.UTF8String);
        self.state = 3;
    } else if ([s hasPrefix:@"error:"]) {
        [self fail:s];
    } else if ([s hasPrefix:@"shot:"] && getenv("SHIN_DEV_SMOKE")) {
        NSString *name = [s substringFromIndex:5];
        if ([name rangeOfString:@"/"].location != NSNotFound) return;
        NSString *folder = [NSString stringWithUTF8String:getenv("SHIN_DEV_SMOKE")];
        NSString *path = [folder stringByAppendingPathComponent:[name stringByAppendingString:@".png"]];
        NSTask *shot = [[NSTask alloc] init];
        shot.executableURL = [NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
        shot.arguments = @[@"-x",@"-o",[NSString stringWithFormat:@"-l%ld",(long)self.view.window.windowNumber],path];
        [shot launchAndReturnError:nil];
    }
}
@end

void ink_close(void) {
    [current.view.configuration.userContentController removeScriptMessageHandlerForName:@"ink"];
    [current.view stopLoading];
    [current.view removeFromSuperview];
    current = nil;
}

int ink_begin(const char *page, const char *script, float gain) {
    if (!NSThread.isMainThread) return -1;
    ink_close();
    // A background or minimised game can have neither a key nor a visible
    // window. Mount the duel on the renderer that owns this game's frame.
    NSWindow *parent = nil;
    Class renderView = NSClassFromString(@"RenderViewClass");
    for (NSWindow *win in NSApp.windows) {
        if (renderView && [win.contentView isKindOfClass:renderView]) { parent=win; break; }
    }
    if (!parent) parent = NSApp.keyWindow ?: NSApp.mainWindow;
    if (!parent) for (NSWindow *win in NSApp.windows) {
        if (win.isVisible && win.contentView) {parent=win;break;}
    }
    if (!parent) return -1;
    NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:page]];
    NSString *data = [NSString stringWithContentsOfFile:[NSString stringWithUTF8String:script] encoding:NSUTF8StringEncoding error:nil];
    if (!data) return -1;
    current = [[InkSession alloc] init];
    current.state = 1;
    current.command = [NSString stringWithFormat:@"void window.playCampaign(%@,%s)", data, getenv("SHIN_DEV_SMOKE")?"true":"false"];
    WKWebViewConfiguration *config = [[WKWebViewConfiguration alloc] init];
    config.websiteDataStore = [WKWebsiteDataStore nonPersistentDataStore];
    config.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeNone;
    NSString *setup=[NSString stringWithFormat:@"window.inkSilent=%s;window.inkGain=%f;",gain>0?"false":"true",gain];
    [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:setup injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    [config.userContentController addScriptMessageHandler:current name:@"ink"];
    InkView *view = [[InkView alloc] initWithFrame:parent.contentView.bounds configuration:config];
    current.view = view;
    view.navigationDelegate = current;
    view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    view.alphaValue = 0.01;
    [parent.contentView addSubview:view];
    [view loadFileURL:url allowingReadAccessToURL:url];
    return 1;
}
int ink_status(void) {
    InkSession *session = current;
    double now = NSProcessInfo.processInfo.systemUptime;
    if (session.state == 2 && !session.pending && now-session.lastPoll >= 0.075) {
        session.pending=YES;
        session.lastPoll=now;
        [session.view evaluateJavaScript:@"window.inkPump()" completionHandler:^(id value, NSError *error) {
            session.pending=NO;
            if (error) [session fail:error.localizedDescription];
            if (getenv("SHIN_DEV_SMOKE") && now-session.lastLog>3) {
                fprintf(stderr,"演出时钟 %s\n",[[value description] UTF8String]);
                session.lastLog=now;
            }
        }];
    }
    return session.state;
}
void ink_pause(void) {
    [current.view evaluateJavaScript:@"window.toggleInk()" completionHandler:nil];
}
