#!/bin/sh
# kwin-test.sh <test binary> <test name>: runs an ignored test inside a KWin of its own, without this desktop.
S=$(dirname "$(readlink -f "$0")")
D=$(mktemp -d /tmp/nd-kwin-XXXX); mkdir -m 700 "$D/run"
cat > "$D/bus.conf" <<X
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
X
printf '#!/bin/sh\nsleep 1\nXDG_CURRENT_DESKTOP=KDE "%s" "%s" --ignored --nocapture > "%s/out" 2>&1\n' "$1" "$2" "$D" > "$D/in.sh"; chmod +x "$D/in.sh"
timeout 100 bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /run --tmpfs /tmp --bind "$D" "$D" --ro-bind "$S" "$S" --unshare-net --unshare-pid --die-with-parent \
  --unsetenv DISPLAY --unsetenv WAYLAND_DISPLAY --unsetenv DBUS_SESSION_BUS_ADDRESS --setenv XDG_RUNTIME_DIR "$D/run" --setenv XDG_CONFIG_HOME "$D/run" --setenv XDG_CACHE_HOME "$D/run" \
  dbus-run-session --config-file="$D/bus.conf" -- kwin_wayland --virtual --no-lockscreen --no-global-shortcuts --width 800 --height 600 --socket nd-t --exit-with-session "$D/in.sh" > "$D/kwin.log" 2>&1
grep -v "^$" "$D/out" | cut -c1-900 | tail -12
rm -rf "$D"
