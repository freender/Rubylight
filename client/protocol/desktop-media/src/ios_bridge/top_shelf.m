// The game on the Apple TV's Top Shelf, left for the extension in the folder both share
// (desktop/packaging/tvos/NightjarTopShelf.swift). tvOS lets an app write only to its caches there.
#import <Foundation/Foundation.h>
#import <TVServices/TVServices.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

static NSURL *nj_tv_top_shelf_folder(void) {
    // Whoever signs the app may rename it, and the group with it.
    NSString *app = NSBundle.mainBundle.bundleIdentifier;
    if (!app) {
        return nil;
    }
    NSURL *group = [NSFileManager.defaultManager
        containerURLForSecurityApplicationGroupIdentifier:[@"group." stringByAppendingString:app]];
    return [group URLByAppendingPathComponent:@"Library/Caches/TopShelf" isDirectory:YES];
}

// `game` is JSON of {"title", "link", "image"}, where "image" names the file `picture` is kept in.
// False when the signature came without the shared folder, or nothing could be written.
bool nj_tv_top_shelf_show(const char *game, const char *image, const uint8_t *picture, size_t len) {
    @autoreleasepool {
        NSURL *folder = nj_tv_top_shelf_folder();
        NSString *name = image ? [NSString stringWithUTF8String:image] : nil;
        if (!folder || !game || !name || !picture) {
            return false;
        }
        [NSFileManager.defaultManager createDirectoryAtURL:folder
                               withIntermediateDirectories:YES
                                                attributes:nil
                                                     error:NULL];
        NSData *art = [NSData dataWithBytes:picture length:len];
        NSData *json = [NSData dataWithBytes:game length:strlen(game)];
        NSURL *file = [folder URLByAppendingPathComponent:@"game.json"];
        NSURL *poster = [folder URLByAppendingPathComponent:name];
        // Mostly the game is still the one an earlier run left.
        if ([json isEqualToData:[NSData dataWithContentsOfURL:file]] &&
            [NSFileManager.defaultManager fileExistsAtPath:poster.path]) {
            return true;
        }
        if (![art writeToURL:poster atomically:YES] || ![json writeToURL:file atomically:YES]) {
            return false;
        }
        NSArray<NSString *> *files = [NSFileManager.defaultManager contentsOfDirectoryAtPath:folder.path error:NULL];
        for (NSString *old in files) {
            if (![old isEqualToString:name] && ![old isEqualToString:@"game.json"]) {
                [NSFileManager.defaultManager removeItemAtURL:[folder URLByAppendingPathComponent:old] error:NULL];
            }
        }
        [TVTopShelfContentProvider topShelfContentDidChange];
        return true;
    }
}

void nj_tv_top_shelf_clear(void) {
    @autoreleasepool {
        NSURL *folder = nj_tv_top_shelf_folder();
        if (folder && [NSFileManager.defaultManager removeItemAtURL:folder error:NULL]) {
            [TVTopShelfContentProvider topShelfContentDidChange];
        }
    }
}
