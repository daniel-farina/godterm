#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <sys/wait.h>
#include <unistd.h>

#pragma clang diagnostic ignored "-Wdeprecated-declarations"

@interface GTView : WKWebView
@property(nonatomic, strong) NSEvent *lastDown;
@end

@implementation GTView
- (void)mouseDown:(NSEvent *)ev {
    self.lastDown = ev;
    [super mouseDown:ev];
}
@end

@interface GTShell : NSObject <NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler>
@property(nonatomic, strong) NSWindow *win;
@property(nonatomic, strong) GTView *web;
@property(nonatomic, copy) NSURL *homeURL;
@property(nonatomic, copy) NSString *pendingTab;
@property(nonatomic, assign) NSInteger localPort;
@end

@implementation GTShell

- (void)alignTrafficLights {
    NSArray<NSNumber *> *btns = @[@(NSWindowCloseButton), @(NSWindowMiniaturizeButton), @(NSWindowZoomButton)];
    for (NSNumber *n in btns) {
        NSButton *b = [self.win standardWindowButton:(NSWindowButton)n.unsignedIntegerValue];
        if (!b || !b.superview) continue;
        NSRect f = b.frame;
        CGFloat sh = b.superview.bounds.size.height;
        CGFloat targetY = MAX(1.0, sh - 20.0 - (f.size.height * 0.5));
        if (fabs(f.origin.y - targetY) > 0.5) {
            f.origin.y = targetY;
            b.frame = f;
        }
    }
}

- (void)openInExternalBrowser:(NSURL *)url {
    if (!url) return;
    NSString *scheme = url.scheme.lowercaseString;
    if (![scheme isEqualToString:@"http"] && ![scheme isEqualToString:@"https"]) return;
    NSURL *safari = [[NSWorkspace sharedWorkspace] URLForApplicationToOpenURL:[NSURL URLWithString:@"https://godterm.com"]];
    if (safari && ![safari.path.lastPathComponent isEqualToString:@"GodTerm.app"]) {
        [[NSWorkspace sharedWorkspace] openURLs:@[url]
                        withApplicationAtURL:safari
                               configuration:[NSWorkspaceOpenConfiguration configuration]
                           completionHandler:nil];
        return;
    }
    [[NSWorkspace sharedWorkspace] openURL:url];
}

- (void)reloadPage:(id)sender { [self.web reload]; }
- (void)hardReloadPage:(id)sender {
    NSSet *kinds = [WKWebsiteDataStore allWebsiteDataTypes];
    NSMutableSet *cacheOnly = [NSMutableSet set];
    for (NSString *k in @[WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeOfflineWebApplicationCache, WKWebsiteDataTypeServiceWorkerRegistrations]) {
        if ([kinds containsObject:k]) [cacheOnly addObject:k];
    }
    [[WKWebsiteDataStore defaultDataStore] removeDataOfTypes:cacheOnly
                                               modifiedSince:[NSDate distantPast]
                                           completionHandler:^{ [self.web reloadFromOrigin]; }];
}
- (void)zoomInPage:(id)sender { self.web.pageZoom = MIN(2.5, self.web.pageZoom + 0.1); }
- (void)zoomOutPage:(id)sender { self.web.pageZoom = MAX(0.5, self.web.pageZoom - 0.1); }
- (void)zoomResetPage:(id)sender { self.web.pageZoom = 1.0; }
- (void)openExternalHome:(id)sender { [self openInExternalBrowser:self.homeURL]; }

- (void)setupMenus {
    NSMenu *bar = [[NSMenu alloc] init];
    NSMenu *(^addSub)(NSString *) = ^NSMenu *(NSString *title) {
        NSMenuItem *top = [[NSMenuItem alloc] init];
        NSMenu *m = [[NSMenu alloc] initWithTitle:title];
        top.submenu = m;
        [bar addItem:top];
        return m;
    };
    NSMenu *appM = addSub(@"GodTerm");
    [appM addItemWithTitle:@"About GodTerm" action:@selector(orderFrontStandardAboutPanel:) keyEquivalent:@""];
    NSMenuItem *ext = [appM addItemWithTitle:@"Open Web App in Browser" action:@selector(openExternalHome:) keyEquivalent:@"O"];
    ext.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagShift;
    [appM addItem:[NSMenuItem separatorItem]];
    [appM addItemWithTitle:@"Hide GodTerm" action:@selector(hide:) keyEquivalent:@"h"];
    [appM addItem:[NSMenuItem separatorItem]];
    [appM addItemWithTitle:@"Quit GodTerm" action:@selector(terminate:) keyEquivalent:@"q"];

    NSMenu *editM = addSub(@"Edit");
    struct { NSString *t; SEL s; NSString *k; } edits[] = {
        {@"Undo", NSSelectorFromString(@"undo:"), @"z"},
        {@"Redo", NSSelectorFromString(@"redo:"), @"Z"},
        {nil, NULL, nil},
        {@"Cut", @selector(cut:), @"x"},
        {@"Copy", @selector(copy:), @"c"},
        {@"Paste", @selector(paste:), @"v"},
        {@"Select All", @selector(selectAll:), @"a"},
    };
    for (size_t i = 0; i < sizeof(edits)/sizeof(edits[0]); i++) {
        if (!edits[i].t) [editM addItem:[NSMenuItem separatorItem]];
        else [editM addItemWithTitle:edits[i].t action:edits[i].s keyEquivalent:edits[i].k];
    }

    NSMenu *viewM = addSub(@"View");
    [viewM addItemWithTitle:@"Reload" action:@selector(reloadPage:) keyEquivalent:@"r"];
    NSMenuItem *hr = [viewM addItemWithTitle:@"Hard Reload" action:@selector(hardReloadPage:) keyEquivalent:@"R"];
    hr.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagShift;
    [viewM addItem:[NSMenuItem separatorItem]];
    [viewM addItemWithTitle:@"Actual Size" action:@selector(zoomResetPage:) keyEquivalent:@"0"];
    [viewM addItemWithTitle:@"Zoom In" action:@selector(zoomInPage:) keyEquivalent:@"="];
    [viewM addItemWithTitle:@"Zoom Out" action:@selector(zoomOutPage:) keyEquivalent:@"-"];
    [viewM addItem:[NSMenuItem separatorItem]];
    NSMenuItem *fs = [viewM addItemWithTitle:@"Toggle Full Screen" action:@selector(toggleFullScreen:) keyEquivalent:@"f"];
    fs.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagControl;

    NSMenu *winM = addSub(@"Window");
    [winM addItemWithTitle:@"Minimize" action:@selector(performMiniaturize:) keyEquivalent:@"m"];
    [winM addItemWithTitle:@"Zoom" action:@selector(performZoom:) keyEquivalent:@""];
    [winM addItemWithTitle:@"Close Window" action:@selector(performClose:) keyEquivalent:@"w"];
    NSApp.windowsMenu = winM;
    NSApp.mainMenu = bar;
}

- (void)applicationDidFinishLaunching:(NSNotification *)note {
    [self setupMenus];
    NSUInteger mask = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable |
                      NSWindowStyleMaskResizable | NSWindowStyleMaskFullSizeContentView;
    NSRect rect = NSMakeRect(0, 0, 1440, 900);
    self.win = [[NSWindow alloc] initWithContentRect:rect styleMask:mask backing:NSBackingStoreBuffered defer:NO];
    self.win.title = @"GodTerm";
    self.win.titleVisibility = NSWindowTitleHidden;
    self.win.titlebarAppearsTransparent = YES;
    self.win.releasedWhenClosed = NO;
    self.win.minSize = NSMakeSize(780, 520);
    self.win.backgroundColor = [NSColor colorWithSRGBRed:0.094 green:0.102 blue:0.122 alpha:1.0];
    self.win.delegate = self;
    [self.win center];
    [self.win setFrameAutosaveName:@"GodTermDesktopFrame"];

    WKWebViewConfiguration *cfg = [[WKWebViewConfiguration alloc] init];
    cfg.applicationNameForUserAgent = @"GodTermDesktop/1.0";
    [cfg.preferences setValue:@YES forKey:@"developerExtrasEnabled"];
    WKUserContentController *ucc = [[WKUserContentController alloc] init];
    NSString *bootJS = @"window.__GODTERM_DESKTOP__=true;if(document.documentElement)document.documentElement.classList.add('gt-desktop');else addEventListener('DOMContentLoaded',function(){document.documentElement.classList.add('gt-desktop')},{once:true});";
    WKUserScript *us = [[WKUserScript alloc] initWithSource:bootJS
                                              injectionTime:WKUserScriptInjectionTimeAtDocumentStart
                                           forMainFrameOnly:YES];
    [ucc addUserScript:us];
    [ucc addScriptMessageHandler:self name:@"gtHost"];
    cfg.userContentController = ucc;

    self.web = [[GTView alloc] initWithFrame:self.win.contentView.bounds configuration:cfg];
    self.web.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    self.web.navigationDelegate = self;
    self.web.UIDelegate = self;
    if ([self.web respondsToSelector:@selector(setValue:forKey:)]) {
        [self.web setValue:@NO forKey:@"drawsBackground"];
    }
    [self.win.contentView addSubview:self.web];
    NSURL *initialURL = self.homeURL;
    if (self.pendingTab.length > 0) {
        NSString *sep = [initialURL.absoluteString containsString:@"?"] ? @"&" : @"?";
        NSURL *withTab = [NSURL URLWithString:[NSString stringWithFormat:@"%@%@tab=%@", initialURL.absoluteString, sep, self.pendingTab]];
        if (withTab) initialURL = withTab;
        self.pendingTab = nil;
    }
    [self.web loadRequest:[NSURLRequest requestWithURL:initialURL]];

    [self.win makeKeyAndOrderFront:nil];
    [self alignTrafficLights];
    [NSApp activateIgnoringOtherApps:YES];
}

- (void)application:(NSApplication *)app openURLs:(NSArray<NSURL *> *)urls {
    NSString *tabId = nil;
    for (NSURL *u in urls) {
        if (![u.scheme.lowercaseString isEqualToString:@"godterm"]) continue;
        if ([u.host.lowercaseString isEqualToString:@"tab"] && u.path.length > 1) {
            tabId = [u.path substringFromIndex:1];
        } else {
            NSURLComponents *c = [NSURLComponents componentsWithURL:u resolvingAgainstBaseURL:NO];
            for (NSURLQueryItem *q in c.queryItems) {
                if ([q.name isEqualToString:@"tab"] && q.value.length > 0) tabId = q.value;
            }
        }
    }
    if (tabId) {
        NSCharacterSet *safe = [NSCharacterSet characterSetWithCharactersInString:@"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-"];
        if ([tabId rangeOfCharacterFromSet:safe.invertedSet].location != NSNotFound) tabId = nil;
    }
    if (!self.web) {
        if (tabId) self.pendingTab = tabId;
        return;
    }
    if (self.win) {
        if (self.win.isMiniaturized) [self.win deminiaturize:nil];
        [self.win makeKeyAndOrderFront:nil];
        [self alignTrafficLights];
    }
    [NSApp activateIgnoringOtherApps:YES];
    if (tabId.length > 0) {
        NSString *js = [NSString stringWithFormat:@"window.__gtShowTab&&window.__gtShowTab('%@')", tabId];
        [self.web evaluateJavaScript:js completionHandler:nil];
    }
}

- (void)windowDidResize:(NSNotification *)n { [self alignTrafficLights]; }
- (void)windowDidEnterFullScreen:(NSNotification *)n {
    [self.web evaluateJavaScript:@"document.documentElement.classList.add('gt-fullscreen')" completionHandler:nil];
}
- (void)windowDidExitFullScreen:(NSNotification *)n {
    [self.web evaluateJavaScript:@"document.documentElement.classList.remove('gt-fullscreen')" completionHandler:nil];
    dispatch_async(dispatch_get_main_queue(), ^{ [self alignTrafficLights]; });
}

- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)flag {
    if (self.win) {
        if (self.win.isMiniaturized) [self.win deminiaturize:nil];
        [self.win makeKeyAndOrderFront:nil];
        [self alignTrafficLights];
    }
    return YES;
}

- (void)userContentController:(WKUserContentController *)ucc didReceiveScriptMessage:(WKScriptMessage *)msg {
    if (![msg.body isKindOfClass:[NSString class]]) return;
    NSString *cmd = (NSString *)msg.body;
    if ([cmd isEqualToString:@"drag"] && self.web.lastDown) {
        [self.win performWindowDragWithEvent:self.web.lastDown];
    } else if ([cmd isEqualToString:@"zoom"]) {
        [self.win zoom:nil];
    } else if ([cmd isEqualToString:@"openBrowser"]) {
        [self openInExternalBrowser:self.web.URL ?: self.homeURL];
    } else if ([cmd hasPrefix:@"openUrl:"]) {
        NSString *raw = [cmd substringFromIndex:8];
        if (raw.length > 0 && raw.length <= 8192) {
            NSURL *u = [NSURL URLWithString:raw];
            if (u) [self openInExternalBrowser:u];
        }
    }
}

- (BOOL)isLocalGodTermURL:(NSURL *)url {
    if (!url) return NO;
    NSString *h = url.host.lowercaseString;
    if (![h isEqualToString:@"127.0.0.1"] && ![h isEqualToString:@"localhost"]) return NO;
    NSInteger p = url.port ? url.port.integerValue : 80;
    return p == self.localPort;
}

- (void)webView:(WKWebView *)wv decidePolicyForNavigationAction:(WKNavigationAction *)act
decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
    NSURL *u = act.request.URL;
    if (!u || [u.scheme isEqualToString:@"about"] || [u.scheme isEqualToString:@"blob"] || [u.scheme isEqualToString:@"data"]) {
        decide(WKNavigationActionPolicyAllow);
        return;
    }
    if (act.targetFrame && !act.targetFrame.isMainFrame) {
        decide(WKNavigationActionPolicyAllow);
        return;
    }
    if ([self isLocalGodTermURL:u]) {
        decide(WKNavigationActionPolicyAllow);
        return;
    }
    [self openInExternalBrowser:u];
    decide(WKNavigationActionPolicyCancel);
}

- (WKWebView *)webView:(WKWebView *)wv createWebViewWithConfiguration:(WKWebViewConfiguration *)cfg
   forNavigationAction:(WKNavigationAction *)act windowFeatures:(WKWindowFeatures *)wf {
    NSURL *u = act.request.URL;
    NSString *scheme = u.scheme.lowercaseString;
    if (u && ([scheme isEqualToString:@"http"] || [scheme isEqualToString:@"https"])) {
        [self openInExternalBrowser:u];
    }
    return nil;
}

- (void)webView:(WKWebView *)wv requestMediaCapturePermissionForOrigin:(WKSecurityOrigin *)origin
initiatedByFrame:(WKFrameInfo *)frame type:(WKMediaCaptureType)type
decisionHandler:(void (^)(WKPermissionDecision))decisionHandler API_AVAILABLE(macos(12.0)) {
    NSString *h = origin.host.lowercaseString;
    if ([h isEqualToString:@"127.0.0.1"] || [h isEqualToString:@"localhost"]) {
        decisionHandler(WKPermissionDecisionGrant);
    } else {
        decisionHandler(WKPermissionDecisionPrompt);
    }
}

- (void)webView:(WKWebView *)wv runOpenPanelWithParameters:(WKOpenPanelParameters *)params
initiatedByFrame:(WKFrameInfo *)frame completionHandler:(void (^)(NSArray<NSURL *> *))done {
    NSOpenPanel *p = [NSOpenPanel openPanel];
    p.allowsMultipleSelection = params.allowsMultipleSelection;
    if ([params respondsToSelector:@selector(allowsDirectories)]) {
        p.canChooseDirectories = params.allowsDirectories;
    }
    p.canChooseFiles = YES;
    [p beginSheetModalForWindow:self.win completionHandler:^(NSModalResponse r) {
        done(r == NSModalResponseOK ? p.URLs : nil);
    }];
}

@end

static NSString *runCapture(NSString *sh, NSString *arg) {
    NSTask *t = [[NSTask alloc] init];
    t.launchPath = @"/bin/sh";
    t.arguments = arg ? @[sh, arg] : @[sh];
    NSPipe *pipe = [NSPipe pipe];
    t.standardOutput = pipe;
    t.standardError = [NSFileHandle fileHandleWithNullDevice];
    @try {
        [t launch];
        NSData *d = [[pipe fileHandleForReading] readDataToEndOfFile];
        [t waitUntilExit];
        return [[[NSString alloc] initWithData:d encoding:NSUTF8StringEncoding]
            stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    } @catch (NSException *e) {
        return @"";
    }
}

int main(int argc, char **argv) {
    @autoreleasepool {
        char exe[PATH_MAX];
        uint32_t sz = sizeof(exe);
        if (_NSGetExecutablePath(exe, &sz) != 0) return 1;
        char real_exe[PATH_MAX];
        if (!realpath(exe, real_exe)) strncpy(real_exe, exe, sizeof(real_exe) - 1);
        char *slash = strrchr(real_exe, '/');
        if (!slash) return 1;
        *slash = '\0';
        slash = strrchr(real_exe, '/');
        if (!slash) return 1;
        *slash = '\0';

        char bin_file[PATH_MAX], launcher[PATH_MAX];
        snprintf(bin_file, sizeof(bin_file), "%s/Resources/bin.path", real_exe);
        snprintf(launcher, sizeof(launcher), "%s/Resources/launcher.sh", real_exe);

        if (argc > 1 && strcmp(argv[1], "--request-chrome-access") == 0) {
            char bin[PATH_MAX];
            bin[0] = '\0';
            FILE *f = fopen(bin_file, "r");
            if (f) {
                if (fgets(bin, sizeof(bin), f)) {
                    size_t len = strlen(bin);
                    while (len > 0 && (bin[len - 1] == '\n' || bin[len - 1] == '\r')) bin[--len] = '\0';
                }
                fclose(f);
            }
            if (bin[0] == '\0') {
                snprintf(bin, sizeof(bin), "%s/MacOS/godterm-cli", real_exe);
            }

            pid_t pid = fork();
            if (pid == 0) {
                char *args[] = { bin, "refresh-chrome-profiles", NULL };
                execv(bin, args);
                _exit(127);
            }
            int st = 0;
            if (pid > 0) waitpid(pid, &st, 0);
            if (!WIFEXITED(st) || WEXITSTATUS(st) != 0) {
                char *open_args[] = {
                    "/usr/bin/open",
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
                    NULL
                };
                execv("/usr/bin/open", open_args);
            }
            return 0;
        }

        if (argc > 1 && strcmp(argv[1], "--backend-only") == 0) {
            char *args[] = { "/bin/sh", launcher, "--backend-only", NULL };
            execv("/bin/sh", args);
            return 1;
        }

        NSString *launcherPath = [NSString stringWithUTF8String:launcher];
        NSString *target = runCapture(launcherPath, @"--ensure-backend");
        if ([target isEqualToString:@"tui"] || target.length == 0) {
            char *args[] = { "/bin/sh", launcher, "--tui", NULL };
            execv("/bin/sh", args);
            return 1;
        }

        NSURL *url = [NSURL URLWithString:target];
        if (!url) return 1;

        pid_t me = getpid();
        NSArray<NSRunningApplication *> *running =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:@"dev.godterm.launcher"];
        for (NSRunningApplication *r in running) {
            if (r.processIdentifier != me && !r.isTerminated) {
                [r activateWithOptions:NSApplicationActivateIgnoringOtherApps];
                return 0;
            }
        }

        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        GTShell *shell = [[GTShell alloc] init];
        shell.homeURL = url;
        shell.localPort = url.port ? url.port.integerValue : 7878;
        app.delegate = shell;
        [app run];
        return 0;
    }
}
