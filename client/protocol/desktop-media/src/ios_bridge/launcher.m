// UIKit owns the action sheet and the edge gesture. SDL polls their results on the main thread.
#import <UIKit/UIKit.h>
#include "edge_swipe.h"

extern UIWindow *nj_ios_active_window(void *ui_window);
extern bool nj_ios_text_field_editing(void *ui_window);

enum { NJSheetUnavailable = -3, NJSheetDismissed = -2, NJSheetPending = -1 };
// As in launcher.rs.
typedef NS_ENUM(int32_t, NJSwipe) { NJSwipeNone, NJSwipeMoved, NJSwipeBack, NJSwipeStays };

@interface NJPhoneLauncher : NSObject <UIAdaptivePresentationControllerDelegate, UIGestureRecognizerDelegate>
@property(nonatomic, strong) UIScreenEdgePanGestureRecognizer *edge;
@property(nonatomic, strong) UITapGestureRecognizer *contacts;
@property(nonatomic, assign) BOOL singleFinger;
@property(nonatomic, assign) NJSwipe swipe;
@property(nonatomic, assign) CGFloat along;
@property(nonatomic, copy) UIContentSizeCategory textSize;
@property(nonatomic, assign) CGFloat body;
@property(nonatomic, strong) UIAlertController *sheet;
@property(nonatomic, assign) uint64_t menu;
@property(nonatomic, assign) int32_t choice;
- (void)watchBack:(UIView *)view;
- (void)closeSheet;
@end

@implementation NJPhoneLauncher

- (void)watchBack:(UIView *)view {
    UIRectEdge side = view.effectiveUserInterfaceLayoutDirection == UIUserInterfaceLayoutDirectionRightToLeft
        ? UIRectEdgeRight : UIRectEdgeLeft;
    UIView *scope = view.window ?: view;
    if (self.edge && (self.edge.view != view || self.edge.edges != side || self.contacts.view != scope)) {
        [self.edge.view removeGestureRecognizer:self.edge];
        [self.contacts.view removeGestureRecognizer:self.contacts];
        self.edge = nil;
        self.contacts = nil;
        self.singleFinger = NO;
        self.swipe = NJSwipeNone;
    }
    if (!view || self.edge) return;
    // The edge recognizer ignores later fingers. Observe new contacts across
    // this window, declining every event so the observer never claims a tap.
    self.contacts = [[UITapGestureRecognizer alloc] initWithTarget:nil action:NULL];
    self.contacts.delegate = self;
    [scope addGestureRecognizer:self.contacts];
    self.edge = [[UIScreenEdgePanGestureRecognizer alloc] initWithTarget:self action:@selector(swiped:)];
    self.edge.edges = side;
    self.edge.maximumNumberOfTouches = 1;
    self.edge.allowedTouchTypes = @[@(UITouchTypeDirect)];
    self.edge.delegate = self;
    [view addGestureRecognizer:self.edge];
}

- (BOOL)gestureRecognizer:(UIGestureRecognizer *)recognizer shouldReceiveEvent:(UIEvent *)event {
    if (recognizer != self.contacts) return YES;
    UIWindow *window = self.edge.view.window;
    if (window && event.type == UIEventTypeTouches) {
        unsigned fingers = 0;
        BOOL began = NO;
        for (UITouch *touch in [event touchesForWindow:window]) {
            if (touch.type != UITouchTypeDirect) continue;
            fingers++;
            began |= touch.phase == UITouchPhaseBegan;
        }
        self.singleFinger = nj_edge_single(self.singleFinger, began, fingers);
    }
    return NO;
}

- (BOOL)gestureRecognizerShouldBegin:(UIGestureRecognizer *)recognizer {
    UIWindow *window = recognizer.view.window;
    return self.singleFinger && window.isKeyWindow && !window.rootViewController.presentedViewController
        && !nj_ios_text_field_editing((__bridge void *)window);
}

- (void)swiped:(UIScreenEdgePanGestureRecognizer *)edge {
    if (edge != self.edge) return;
    CGPoint delta = [edge translationInView:edge.view];
    CGFloat direction = edge.edges == UIRectEdgeRight ? -1 : 1;
    CGFloat distance = delta.x * direction;
    CGFloat width = edge.view.bounds.size.width;
    switch (edge.state) {
    case UIGestureRecognizerStateBegan:
    case UIGestureRecognizerStateChanged:
        self.swipe = NJSwipeMoved;
        self.along = width > 0 ? fmax(distance / width, 0) * direction : 0;
        break;
    case UIGestureRecognizerStateEnded: {
        CGFloat speed = [edge velocityInView:edge.view].x * direction;
        self.swipe = nj_edge_back(self.singleFinger, width, distance, delta.y, speed)
            ? NJSwipeBack : NJSwipeStays;
        break;
    }
    default:
        self.swipe = NJSwipeStays;
        break;
    }
}

- (void)presentationControllerDidDismiss:(UIPresentationController *)controller {
    if (controller.presentedViewController == self.sheet && self.choice == NJSheetPending) {
        self.choice = NJSheetDismissed;
    }
}

- (void)closeSheet {
    UIAlertController *sheet = self.sheet;
    self.sheet = nil;
    self.choice = NJSheetDismissed;
    if (sheet.presentingViewController && !sheet.isBeingDismissed) {
        [sheet dismissViewControllerAnimated:NO completion:nil];
    }
}
@end

// The app has one launcher. Only the app's window participates, never its external monitor.
static NJPhoneLauncher *launcher;

static NJPhoneLauncher *phoneLauncher(void) {
    if (!launcher) launcher = [NJPhoneLauncher new];
    return launcher;
}

int32_t nj_ios_launcher_update(void *ui_window, bool back, bool keep_menu, float sizes[4]) {
    @autoreleasepool {
        NJPhoneLauncher *phone = phoneLauncher();
        UIView *view = nj_ios_active_window(ui_window).rootViewController.view;
        if (!keep_menu) [phone closeSheet];
        [phone watchBack:back ? view : nil];
        UITraitCollection *traits = view.traitCollection;
        if (![phone.textSize isEqualToString:traits.preferredContentSizeCategory]) {
            phone.textSize = traits.preferredContentSizeCategory;
            phone.body = [UIFont preferredFontForTextStyle:UIFontTextStyleBody
                             compatibleWithTraitCollection:traits].pointSize;
        }
        CGRect safe = UIEdgeInsetsInsetRect(view.bounds, view.safeAreaInsets);
        sizes[0] = (float)phone.body;
        sizes[1] = (float)safe.size.width;
        sizes[2] = (float)safe.size.height;
        sizes[3] = (float)phone.along;
        // A second finger lets go of the page while the first is still down.
        NJSwipe swipe = phone.swipe;
        if (swipe == NJSwipeMoved && !phone.singleFinger) swipe = NJSwipeStays;
        if (swipe != NJSwipeMoved) phone.swipe = NJSwipeNone;
        return swipe;
    }
}

void nj_ios_launcher_detach(void) {
    [launcher watchBack:nil];
    [launcher closeSheet];
    launcher = nil;
}

// Return a choice only after the presentation has ended, so the resulting action can present
// another controller (the share sheet or a file picker) immediately. A changed target or menu
// invalidates every old index, including a selection in the middle of its dismissal animation.
int32_t nj_ios_poll_menu(uint64_t menu) {
    NJPhoneLauncher *phone = launcher;
    UIAlertController *sheet = phone.sheet;
    if (!sheet) return NJSheetUnavailable;
    if (phone.menu != menu) {
        [phone closeSheet];
        return NJSheetDismissed;
    }
    if (sheet.presentingViewController || sheet.isBeingPresented || sheet.isBeingDismissed) {
        return NJSheetPending;
    }
    int32_t choice = phone.choice;
    [phone closeSheet];
    return choice == NJSheetPending ? NJSheetDismissed : choice;
}

bool nj_ios_open_menu(uint64_t menu, const char *title, const char *const *labels,
                      const bool *destructive, int32_t count, const char *cancel) {
    @autoreleasepool {
        UIViewController *presenter = nj_ios_active_window(NULL).rootViewController;
        if (!presenter.view.window || presenter.presentedViewController || count <= 0) return false;
        NJPhoneLauncher *phone = phoneLauncher();
        UIAlertController *sheet = [UIAlertController alertControllerWithTitle:@(title)
            message:nil preferredStyle:UIAlertControllerStyleActionSheet];
        __weak UIAlertController *active = sheet;
        for (int32_t i = 0; i < count; ++i) {
            UIAlertActionStyle style = destructive[i] ? UIAlertActionStyleDestructive : UIAlertActionStyleDefault;
            [sheet addAction:[UIAlertAction actionWithTitle:@(labels[i]) style:style handler:^(UIAlertAction *action) {
                if (launcher.sheet == active) launcher.choice = i;
            }]];
        }
        [sheet addAction:[UIAlertAction actionWithTitle:@(cancel) style:UIAlertActionStyleCancel
            handler:^(UIAlertAction *action) {
                if (launcher.sheet == active) launcher.choice = NJSheetDismissed;
            }]];
        UIPopoverPresentationController *popover = sheet.popoverPresentationController;
        if (popover) {
            popover.sourceView = presenter.view;
            CGRect frame = presenter.view.bounds;
            popover.sourceRect = CGRectMake(CGRectGetMidX(frame), CGRectGetMidY(frame), 1, 1);
            popover.permittedArrowDirections = 0;
        }
        phone.menu = menu;
        phone.sheet = sheet;
        phone.choice = NJSheetPending;
        [phone watchBack:nil];
        [presenter presentViewController:sheet animated:YES completion:nil];
        sheet.presentationController.delegate = phone;
        return true;
    }
}
