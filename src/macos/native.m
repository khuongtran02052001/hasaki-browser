// AppKit owns controls and input. Only the page itself is a WKWebView.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#import <Security/Security.h>
extern void hs_event(const char *);
extern void hs_draw(void);
extern char *hs_lookup(const char *);
extern void hs_free(char *);
static NSString *str(const char *s){return [NSString stringWithUTF8String:s] ?: @"";}
static NSColor *rgb(unsigned c){
    return [NSColor colorWithSRGBRed:((c>>16)&255)/255. green:((c>>8)&255)/255. blue:(c&255)/255. alpha:1];
}
void hs_path(const float *xy,size_t n,unsigned color,float width,unsigned end,float y,float z){
    if(!n)return;
    NSBezierPath *p=[NSBezierPath bezierPath];
    [p moveToPoint:NSMakePoint(xy[0],xy[1])];
    for(size_t i=1;i<n;i++)[p lineToPoint:NSMakePoint(xy[2*i],xy[2*i+1])];
    [rgb(color) set];
    if(width){p.lineWidth=width;p.lineCapStyle=NSLineCapStyleRound;p.lineJoinStyle=NSLineJoinStyleRound;[p stroke];}
    else if(end){
        [NSGraphicsContext saveGraphicsState];[p addClip];
        [[[NSGradient alloc]initWithStartingColor:rgb(color) endingColor:rgb(end)]
         drawFromPoint:NSMakePoint(0,y) toPoint:NSMakePoint(0,z) options:NSGradientDrawsBeforeStartingLocation|NSGradientDrawsAfterEndingLocation];
        [NSGraphicsContext restoreGraphicsState];
    }else [p fill];
}
void hs_text(const char *s,int x,int y,int w,int h,int size,unsigned color,bool bold,bool center){
    NSFont *font=[NSFont systemFontOfSize:size weight:bold?NSFontWeightSemibold:NSFontWeightRegular];
    NSMutableParagraphStyle *style=[NSMutableParagraphStyle new];
    style.lineBreakMode=NSLineBreakByTruncatingTail;
    style.alignment=center?NSTextAlignmentCenter:NSTextAlignmentLeft;
    CGFloat height=ceil(font.ascender-font.descender+font.leading);
    [str(s) drawInRect:NSMakeRect(x,y+(h-height)/2,w,height+1) withAttributes:@{NSFontAttributeName:font,NSForegroundColorAttributeName:rgb(color),NSParagraphStyleAttributeName:style}];
}
@interface HasakiAddress:NSTextField
@end
@implementation HasakiAddress
-(void)mouseDown:(NSEvent *)e{
    NSEventModifierFlags modifiers=NSEventModifierFlagShift|NSEventModifierFlagControl|NSEventModifierFlagCommand|NSEventModifierFlagOption;
    BOOL first=!self.currentEditor&&e.clickCount==1&&!(e.modifierFlags&modifiers);
    [super mouseDown:e];
    // AppKit's field editor has finished tracking any drag selection.
    NSText *editor=self.currentEditor;
    if(first&&editor&&editor.selectedRange.length==0)[editor selectAll:nil];
}
@end
// An attached, non-activating panel stays above the page while the field editor
// retains focus. The panel and its rows exist only while suggestions are visible.
static const int matchHeight=30;
@interface HasakiMatches:NSView
@property(nonatomic,copy) NSArray<NSArray<NSString *> *> *rows;
@property(nonatomic,copy) NSString *query;
@property(nonatomic) NSInteger selected;
@end
@interface HasakiView:NSView<NSTextFieldDelegate,WKScriptMessageHandlerWithReply>
@property(nonatomic,strong) NSTextField *address;
@property(nonatomic,strong) id monitor;
@property(nonatomic,strong) NSPanel *matches;
@property(nonatomic) BOOL requesting;
-(void)dismissSuggestions;
-(void)chooseSuggestion:(NSString *)url;
@end
static HasakiView *shell;
static void hasakiSendEvent(NSString *s){hs_event(s.UTF8String);}
// A hint only. Every window verifies its own profile's on-disk marker.
static NSString *const profileChanged = @"com.hasaki.browser.profileChanged";
void hs_notify_profile(void){
    [NSDistributedNotificationCenter.defaultCenter postNotificationName:profileChanged object:nil userInfo:nil deliverImmediately:YES];
}
@implementation HasakiMatches
-(BOOL)isFlipped{return YES;}
-(BOOL)acceptsFirstMouse:(NSEvent *)e{return YES;}
-(void)drawRect:(NSRect)r{
    BOOL dark=[self.window.appearance.name isEqual:NSAppearanceNameDarkAqua];
    int width=(int)NSWidth(self.bounds),col=width*0.54;
    [rgb(dark?0x172131:0xffffff) setFill];NSRectFill(self.bounds);
    for(NSInteger i=0;i<(NSInteger)self.rows.count;i++){
        int y=(int)i*matchHeight;
        if(i==self.selected){
            [rgb(dark?0x284865:0xe4f2ff) setFill];NSRectFill(NSMakeRect(0,y,width,matchHeight));
        }
        NSArray<NSString *> *row=self.rows[i];
        hs_text(row[0].UTF8String,10,y,col-18,matchHeight,13,dark?0xf0f6fc:0x0f172a,false,false);
        hs_text(row[1].UTF8String,col,y,width-col-10,matchHeight,12,dark?0x93c5fd:0x075985,false,false);
    }
}
-(void)mouseDown:(NSEvent *)e{
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    if(!NSPointInRect(p,self.bounds)||![self.query isEqual:shell.address.currentEditor.string])return;
    NSUInteger index=(NSUInteger)(p.y/matchHeight);
    if(index<self.rows.count)[shell chooseSuggestion:self.rows[index][2]];
}
@end
@implementation HasakiView
-(BOOL)isFlipped{return YES;}
-(void)drawRect:(NSRect)r{hs_draw();}
-(void)viewDidChangeEffectiveAppearance{[super viewDidChangeEffectiveAppearance];hasakiSendEvent(@"appearance");}
-(void)mouseDown:(NSEvent *)e{
    [self.window makeFirstResponder:nil];
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    hasakiSendEvent([NSString stringWithFormat:@"%@:%d:%d",e.clickCount==2?@"double":@"click",(int)p.x,(int)p.y]);
}
-(void)mouseDragged:(NSEvent *)e{
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    hasakiSendEvent([NSString stringWithFormat:@"drag:%d",(int)p.x]);
}
-(void)mouseUp:(NSEvent *)e{
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    hasakiSendEvent([NSString stringWithFormat:@"drop:%d",(int)p.x]);
}
-(void)otherMouseDown:(NSEvent *)e{
    if(e.buttonNumber!=2){[super otherMouseDown:e];return;}
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    hasakiSendEvent([NSString stringWithFormat:@"middle:%d:%d",(int)p.x,(int)p.y]);
}
-(void)scrollWheel:(NSEvent *)e{
    NSPoint p=[self convertPoint:e.locationInWindow fromView:nil];
    CGFloat delta=e.scrollingDeltaY ?: -e.scrollingDeltaX;
    if(delta)hasakiSendEvent([NSString stringWithFormat:@"wheel:%d:%d",delta>0?-1:1,(int)p.y]);
}
-(void)resignWindow:(NSNotification *)note{
    [self dismissSuggestions];
    hasakiSendEvent(@"cancel-drag");
}
-(void)profileDidChange:(NSNotification *)note{hasakiSendEvent(@"profile-changed");}
-(void)commit:(NSTextField *)input{
    [self dismissSuggestions];
    hasakiSendEvent([@"open:" stringByAppendingString:input.stringValue]);
    [self.window makeFirstResponder:nil];
}
-(void)dismissSuggestions{
    self.requesting=NO;
    if(!self.matches)return;
    [self.window removeChildWindow:self.matches];
    [self.matches orderOut:nil];
    self.matches=nil;
}
-(void)chooseSuggestion:(NSString *)url{
    hasakiSendEvent([@"open:" stringByAppendingString:url]);
    [self dismissSuggestions];
    [self.window makeFirstResponder:nil];
}
-(void)controlTextDidChange:(NSNotification *)note{
    NSTextView *editor=(NSTextView *)self.address.currentEditor;
    NSString *query=editor.string;
    if(editor.hasMarkedText||!query.length||query.length>8192){[self dismissSuggestions];return;}
    self.requesting=YES;
    hasakiSendEvent([@"suggest:" stringByAppendingString:query]);
}
-(void)controlTextDidEndEditing:(NSNotification *)note{[self dismissSuggestions];}
-(BOOL)control:(NSControl *)control textView:(NSTextView *)editor doCommandBySelector:(SEL)action{
    if(!self.requesting||editor.hasMarkedText)return NO;
    if(action==@selector(cancelOperation:)){[self dismissSuggestions];return YES;}
    HasakiMatches *list=(HasakiMatches *)self.matches.contentView;
    NSInteger n=list.rows.count;
    if(!n||![list.query isEqual:editor.string])return NO;
    if(action==@selector(moveDown:)||action==@selector(moveUp:)){
        if(action==@selector(moveDown:))list.selected=(list.selected+1)%n;
        else list.selected=list.selected<=0?n-1:list.selected-1;
        list.needsDisplay=YES;
        return YES;
    }
    if(action==@selector(insertNewline:)&&list.selected>=0){
        [self chooseSuggestion:list.rows[list.selected][2]];
        return YES;
    }
    return NO;
}
-(void)menuCommand:(NSMenuItem *)item{hasakiSendEvent(item.representedObject);}
-(void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)m replyHandler:(void (^)(id,NSString *))reply{
    if(!m.frameInfo.mainFrame||![m.body isKindOfClass:NSString.class]||[m.body length]>150){reply(@"",nil);return;}
    char *s=hs_lookup([m.body UTF8String]);reply(str(s),nil);hs_free(s);
}
@end
bool hs_dark(void){return [[[NSApp.effectiveAppearance bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua,NSAppearanceNameDarkAqua]] description] isEqual:NSAppearanceNameDarkAqua];}
void hs_init(void *window){
    NSWindow *win=(__bridge NSWindow *)window;
    shell=[[HasakiView alloc]initWithFrame:win.contentView.bounds];
    shell.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    [win.contentView addSubview:shell];
    [NSNotificationCenter.defaultCenter addObserver:shell selector:@selector(resignWindow:) name:NSWindowDidResignKeyNotification object:win];
    [NSDistributedNotificationCenter.defaultCenter addObserver:shell selector:@selector(profileDidChange:) name:profileChanged object:nil];
    NSTextField *a=[HasakiAddress new];a.bordered=NO;a.drawsBackground=NO;a.focusRingType=NSFocusRingTypeNone;
    a.target=shell;a.action=@selector(commit:);a.font=[NSFont systemFontOfSize:13];a.placeholderString=@"Tìm kiếm hoặc nhập địa chỉ";
    a.delegate=shell;shell.address=a;[shell addSubview:a];
    NSEventMask inputs=NSEventMaskKeyDown|NSEventMaskLeftMouseDown|NSEventMaskRightMouseDown|NSEventMaskOtherMouseDown;
    shell.monitor=[NSEvent addLocalMonitorForEventsMatchingMask:inputs handler:^NSEvent *(NSEvent *e){
        if(e.type!=NSEventTypeKeyDown){
            if(e.window!=shell.matches)[shell dismissSuggestions];
            return e;
        }
        if(e.window!=shell.window || NSApp.modalWindow)return e;
        if(e.keyCode==53 && (NSEvent.pressedMouseButtons&1)){
            hasakiSendEvent(@"cancel-drag");return nil;
        }
        NSUInteger f=e.modifierFlags&(NSEventModifierFlagCommand|NSEventModifierFlagOption|NSEventModifierFlagShift|NSEventModifierFlagControl);
        NSString *key=e.charactersIgnoringModifiers.lowercaseString;
        NSString *cmd=nil;
        if(f==NSEventModifierFlagCommand)cmd=@{@"t":@"new",@"w":@"close",@"k":@"quick",@"l":@"focus",@"r":@"reload",@"d":@"bookmark",@"[":@"back",@"]":@"forward",@"q":@"quit"}[key];
        if(f==(NSEventModifierFlagCommand|NSEventModifierFlagShift)&&[key isEqual:@"t"])cmd=@"restore";
        if(f==(NSEventModifierFlagCommand|NSEventModifierFlagShift)&&[key isEqual:@"b"])cmd=@"marks";
        if(f==(NSEventModifierFlagCommand|NSEventModifierFlagOption)&&[key isEqual:@"i"])cmd=@"devtools";
        if(cmd){[shell dismissSuggestions];hasakiSendEvent(cmd);return nil;}return e;
    }];
}
void hs_suggestions(const char *query,const char *json){
    // A newer edit or dismissal may have overtaken the Rust event in the queue.
    if(!shell.requesting||![shell.address.currentEditor.string isEqual:str(query)])return;
    NSArray *rows=[NSJSONSerialization JSONObjectWithData:[str(json) dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
    if(!rows.count){[shell dismissSuggestions];return;}
    NSRect a=[shell.window convertRectToScreen:[shell convertRect:shell.address.frame toView:nil]];
    CGFloat h=rows.count*matchHeight;
    NSRect frame=NSMakeRect(NSMinX(a),NSMinY(a)-h-6,NSWidth(a),h);
    if(!shell.matches){
        NSPanel *panel=[[NSPanel alloc]initWithContentRect:frame styleMask:NSWindowStyleMaskNonactivatingPanel
                                                    backing:NSBackingStoreBuffered defer:NO];
        panel.becomesKeyOnlyIfNeeded=YES;
        panel.hasShadow=YES;
        panel.appearance=shell.window.appearance;
        panel.contentView=[[HasakiMatches alloc]initWithFrame:NSMakeRect(0,0,NSWidth(a),h)];
        shell.matches=panel;
        [shell.window addChildWindow:panel ordered:NSWindowAbove];
    }
    HasakiMatches *list=(HasakiMatches *)shell.matches.contentView;
    list.query=str(query);list.rows=rows;list.selected=-1;list.needsDisplay=YES;
    [shell.matches setFrame:frame display:YES];
    [shell.matches orderFront:nil];
}
void hs_sync(int x,int y,int w,int h,const char *url,bool dark){
    shell.needsDisplay=YES;
    NSString *mode=dark?NSAppearanceNameDarkAqua:NSAppearanceNameAqua;
    if(![shell.window.appearance.name isEqual:mode])shell.window.appearance=[NSAppearance appearanceNamed:mode];
    NSRect field=NSMakeRect(x,y,w,h);
    if(!NSEqualRects(field,shell.address.frame))[shell dismissSuggestions];
    shell.address.frame=field;
    shell.address.textColor=rgb(dark?0xf0f6fc:0x0f172a);
    if(!shell.address.currentEditor)shell.address.stringValue=str(url);
}
void hs_focus(void){[shell dismissSuggestions];[shell.window makeFirstResponder:shell.address];[shell.address selectText:nil];}
void hs_menu(const char *json){
    NSArray *items=[NSJSONSerialization JSONObjectWithData:[str(json) dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
    NSMenu *m=[NSMenu new];
    for(NSArray *pair in items){
        NSMenuItem *i=[m addItemWithTitle:pair[0] action:@selector(menuCommand:) keyEquivalent:@""];
        i.target=shell;i.representedObject=pair[1];
    }
    [m popUpMenuPositioningItem:nil atLocation:shell.window.mouseLocationOutsideOfEventStream inView:shell.window.contentView];
}
bool hs_alert(const char *message,bool ask){
    NSAlert *a=[NSAlert new];a.messageText=str(message);[a addButtonWithTitle:ask?@"Tiếp tục":@"OK"];
    if(ask)[a addButtonWithTitle:@"Hủy"];return [a runModal]==NSAlertFirstButtonReturn;
}
void hs_prompt(const char *title,const char *prefix){
    NSAlert *a=[NSAlert new];a.messageText=str(title);
    NSTextField *f=[[NSTextField alloc]initWithFrame:NSMakeRect(0,0,340,26)];
    a.accessoryView=f;[a addButtonWithTitle:@"OK"];[a addButtonWithTitle:@"Hủy"];a.window.initialFirstResponder=f;
    if([a runModal]==NSAlertFirstButtonReturn)hasakiSendEvent([str(prefix) stringByAppendingString:f.stringValue]);
}
// Secrets never enter a script, command line, clipboard or the Rust event queue.
void hs_password(const char *profile,const char *origin){
    NSString *account=str(origin);
    NSString *service=[@"HasakiBrowser." stringByAppendingString:str(profile)];
    NSDictionary *query=@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,(__bridge id)kSecAttrService:service,(__bridge id)kSecAttrAccount:account};
    NSMutableDictionary *read=query.mutableCopy;read[(__bridge id)kSecReturnData]=@YES;
    CFTypeRef result=NULL;OSStatus status=SecItemCopyMatching((__bridge CFDictionaryRef)read,&result);
    if(status!=errSecSuccess&&status!=errSecItemNotFound){hs_alert("Không đọc được Keychain.",false);return;}
    NSData *stored=CFBridgingRelease(result);
    NSAlert *a=[NSAlert new];a.messageText=[@"Keychain · " stringByAppendingString:account];
    NSSecureTextField *field=[[NSSecureTextField alloc]initWithFrame:NSMakeRect(0,0,320,26)];
    if(stored)field.stringValue=[[NSString alloc]initWithData:stored encoding:NSUTF8StringEncoding]?:@"";
    a.accessoryView=field;[a addButtonWithTitle:@"Lưu"];[a addButtonWithTitle:@"Hủy"];if(stored)[a addButtonWithTitle:@"Xóa"];
    NSInteger choice=[a runModal];
    if(choice==NSAlertThirdButtonReturn)status=SecItemDelete((__bridge CFDictionaryRef)query);
    else if(choice==NSAlertFirstButtonReturn && field.stringValue.length){
        NSDictionary *data=@{(__bridge id)kSecValueData:[field.stringValue dataUsingEncoding:NSUTF8StringEncoding]};
        if(stored)status=SecItemUpdate((__bridge CFDictionaryRef)query,(__bridge CFDictionaryRef)data);
        else{NSMutableDictionary *add=query.mutableCopy;[add addEntriesFromDictionary:data];status=SecItemAdd((__bridge CFDictionaryRef)add,NULL);}
    }else return;
    if(status!=errSecSuccess)hs_alert("Không cập nhật được Keychain.",false);
}
void hs_stop(void *ptr){[(__bridge WKWebView *)ptr stopLoading];}
void hs_setup(void *ptr,const char *js,const char *rules,const char *url){
    WKWebView *web=(__bridge WKWebView *)ptr;
    WKUserContentController *c=web.configuration.userContentController;
    WKContentWorld *world=[WKContentWorld worldWithName:@"HasakiDictionary"];
    [c addScriptMessageHandlerWithReply:shell contentWorld:world name:@"hasakiLookup"];
    [c addUserScript:[[WKUserScript alloc]initWithSource:str(js) injectionTime:WKUserScriptInjectionTimeAtDocumentEnd forMainFrameOnly:YES inContentWorld:world]];
    NSURL *target=[NSURL URLWithString:str(url)];
    __weak WKWebView *weak=web;
    static WKContentRuleList *compiled;
    void (^ready)(WKContentRuleList *,NSError *)=^(WKContentRuleList *list,NSError *error){
        WKWebView *current=weak;if(!current)return;
        if(!list){hs_alert(error.localizedDescription.UTF8String,false);return;}
        compiled=list;[current.configuration.userContentController addContentRuleList:list];
        [current loadRequest:[NSURLRequest requestWithURL:target]];
    };
    if(compiled)ready(compiled,nil);
    else {
        NSString *source=str(rules);
        NSString *key=[@"Hasaki-network-" stringByAppendingString:[[NSBundle mainBundle]objectForInfoDictionaryKey:@"CFBundleVersion"] ?: @"dev"];
        WKContentRuleListStore *store=[WKContentRuleListStore defaultStore];
        [store lookUpContentRuleListForIdentifier:key completionHandler:^(WKContentRuleList *cached,NSError * __unused err){
            if(cached)ready(cached,nil);
            else [store compileContentRuleListForIdentifier:key encodedContentRuleList:source completionHandler:ready];
        }];
    }
}
