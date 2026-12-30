#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
app=../gen/android/app
main=$app/src/main
package=$main/java/app/ruztune/player
test -f "$package/MainActivity.kt"
cp ./*.kt "$package/"
cp network_security_config.xml "$main/res/xml/"
cp player.pro "$app/"
if [ -f "$main/res/values/ic_launcher_background.xml" ]; then
  sed -i 's/#[0-9A-Fa-f]\{6,8\}/#000000/g' "$main/res/values/ic_launcher_background.xml"
fi
# Install properly proportioned circular adaptive foreground & legacy round icons across all densities
if [ -d "icons" ]; then
  cp -rf icons/mipmap-* "$main/res/"
fi
if ! grep -q 'android:networkSecurityConfig' "$main/AndroidManifest.xml"; then
  sed -i '
    /android.permission.INTERNET/a\
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />\
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />\
    <uses-permission android:name="android.permission.WAKE_LOCK" />\
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    /android:usesCleartextTraffic=/c\
        android:networkSecurityConfig="@xml/network_security_config">\
        <meta-data android:name="android.max_aspect" android:value="2.8" />\
        <service android:name=".MediaPlaybackService" android:exported="true"\
            android:stopWithTask="true" android:foregroundServiceType="mediaPlayback">\
            <intent-filter>\
                <action android:name="android.intent.action.MEDIA_BUTTON" />\
            </intent-filter>\
        </service>
  ' "$main/AndroidManifest.xml"
fi

# Eliminate default Material purple status bar / cutout artifact on tall Android screens
python3 - "$main" <<'PY'
import os, sys, xml.etree.ElementTree as ET

main_dir = sys.argv[1]
android_ns = "http://schemas.android.com/apk/res/android"
ET.register_namespace("android", android_ns)

# 1. Ensure AndroidManifest.xml sets resizeableActivity="true" on application & MainActivity
manifest_path = os.path.join(main_dir, "AndroidManifest.xml")
tree = ET.parse(manifest_path)
root = tree.getroot()
app_el = root.find("application")
if app_el is not None:
    app_el.set(f"{{{android_ns}}}resizeableActivity", "true")
    for act in app_el.findall("activity"):
        act.set(f"{{{android_ns}}}resizeableActivity", "true")
tree.write(manifest_path, encoding="utf-8", xml_declaration=True)

# 2. Patch themes.xml (and values-night/themes.xml if present) to pure dark #0A0B0D & cutout shortEdges
def patch_theme_file(path):
    if not os.path.isfile(path):
        return
    t = ET.parse(path)
    r = t.getroot()
    desired = {
        "colorPrimary": "#0A0B0D",
        "colorPrimaryDark": "#0A0B0D",
        "colorAccent": "#A3E635",
        "android:windowBackground": "#0A0B0D",
        "android:statusBarColor": "@android:color/transparent",
        "android:navigationBarColor": "@android:color/transparent",
        "android:windowLightStatusBar": "false",
    }
    for style in r.findall("style"):
        existing = {item.get("name"): item for item in style.findall("item")}
        for name, val in desired.items():
            if name in existing:
                existing[name].text = val
            else:
                el = ET.SubElement(style, "item", {"name": name})
                el.text = val
    t.write(path, encoding="utf-8", xml_declaration=True)

for rel in ("res/values/themes.xml", "res/values-night/themes.xml"):
    patch_theme_file(os.path.join(main_dir, rel))

# 3. Ensure cutout mode is shortEdges from frame 0 in both day & night themes on API 28+
for src_rel, dst_dir in (
    ("res/values/themes.xml", "res/values-v28"),
    ("res/values-night/themes.xml", "res/values-night-v28"),
):
    src_path = os.path.join(main_dir, src_rel)
    if os.path.isfile(src_path):
        out_dir = os.path.join(main_dir, dst_dir)
        os.makedirs(out_dir, exist_ok=True)
        bt = ET.parse(src_path)
        br = bt.getroot()
        for style in br.findall("style"):
            has_cutout = any(i.get("name") == "android:windowLayoutInDisplayCutoutMode" for i in style.findall("item"))
            if not has_cutout:
                el = ET.SubElement(style, "item", {"name": "android:windowLayoutInDisplayCutoutMode"})
                el.text = "shortEdges"
        bt.write(os.path.join(out_dir, "themes.xml"), encoding="utf-8", xml_declaration=True)
PY

grep -q 'android:name=".MediaPlaybackService"' "$main/AndroidManifest.xml"
