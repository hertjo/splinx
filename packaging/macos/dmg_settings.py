# dmgbuild settings for the Splinx DMG (https://dmgbuild.readthedocs.io): the window's background, icon places and
# the volume icon, written into the image without driving Finder. package.sh passes the paths with -D:
#   app, guide, background, icon
import os.path

app = defines["app"]  # noqa: F821 (given by dmgbuild)
guide = defines["guide"]  # noqa: F821

format = "UDZO"
compression_level = 9
filesystem = "HFS+"
size = None  # as small as the contents allow

files = [app, guide]
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]  # noqa: F821  the volume's icon in Finder and on the desktop

background = defines["background"]  # noqa: F821  1x and 2x in one TIFF (dmg_background.py)
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
window_rect = ((200, 160), (660, 440))  # keep in sync with dmg_background.py
default_view = "icon-view"
show_icon_preview = False
arrange_by = None
icon_size = 112
text_size = 13
icon_locations = {
    os.path.basename(app): (165, 195),
    "Applications": (495, 195),
    os.path.basename(guide): (330, 325),
}
