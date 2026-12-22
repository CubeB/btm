"""The stored lists the learners read: the 14 on The Pass (the fake game directory is one map, The Pass)."""
import glob, os
PASS = ['combat-deaths', 'commander-death', 'display-chat-dither', 'display-debug-overlay', 'display-tab-menu', 'orders-air-fights',
        'orders-factory', 'ui-antinuke-range', 'ui-build-menu', 'ui-click-select', 'ui-debug-keys', 'ui-dialogs', 'ui-scroll-groups',
        'ui-share-chat', 'view-defeat', 'view-follow-structure', 'view-overlays', 'view-victory', 'load-camera',
        'view-bars-builds', 'view-shadow-again', 'view-speed', 'view-pause-pieces', 'view-steps-pieces', 'view-los-off-shots']

def pass_lists():
    if os.environ.get('ALLLISTS'):
        return sorted(glob.glob('/data/reference/displaylists/*.txt.xz'))
    return [p for p in sorted(glob.glob('/data/reference/displaylists/*.txt.xz')) if os.path.basename(p)[:-7] in PASS]
