#!/usr/bin/env bash
# Put Folio on a Surface Duo 2. One script, for people who are not technical
# (docs/EASY-INSTALL.md): it looks after the computer, the download, your
# files, the unlocking and the install, and says what to do on the phone.
#
#   bash install-folio.sh           everything, step by step
#   bash install-folio.sh --check   only look: are this computer and the phone
#                                   ready? It installs, downloads and changes
#                                   nothing
#
# Options:
#   --folder DIR    where the download, the copy of your files and the phone's
#                   own backup go (default ~/Folio-for-Surface-Duo-2)
#   --reinstall     the phone has Folio or OpenDuo already: write it again
#                   (erases what is on it)
#
# It can be stopped (Ctrl-C) and started again at any time: it goes on where
# it was. Nothing on the phone changes before you type ERASE, and Android is
# replaced only after you type yes. The unlock has to be confirmed on the phone
# too. The partitions are written by install-openduo.sh, which comes with the
# download and has its own checks; this script never writes one.
#
# Environment: ADB, FASTBOOT (the tools). It never restarts the adb server and
# asks nothing of other phones on this computer.
set -euo pipefail

REPO=aethelbert/OpenDuo-Folio
GUIDE=https://github.com/$REPO/blob/main/docs/EASY-INSTALL.md
RELEASES=${FOLIO_RELEASES:-https://api.github.com/repos/$REPO/releases}
ZIP=Folio-for-Surface-Duo-2.zip
LAST_ANDROID=2023.501.541 # Microsoft's last; what OpenDuo is tested with
MIN_BATTERY=60
NEED_GB=${FOLIO_NEED_GB:-15}
POLL=${FOLIO_POLL:-2}
WAIT=${FOLIO_WAIT:-1800} # seconds to wait for something done by hand
RULES=${OPENDUO_UDEV_RULES:-/etc/udev/rules.d/51-surface-duo.rules}

export ADB=${ADB:-adb} FASTBOOT=${FASTBOOT:-fastboot}

# --- talking -------------------------------------------------------------------

say() { printf '%s\n' "$*"; }
part() { printf '\n=== %s\n\n' "$*"; }
die() {
    printf '\nStopped: %s\n' "$1" >&2
    shift
    if [ $# -gt 0 ]; then printf '%s\n' "$@" >&2; fi
    exit 1
}
answer() { # answer PROMPT: into ANSWER; no answer at all stops the script
    ANSWER=
    read -r -p "$1" ANSWER || die "no answer. Run this again when you are ready."
}
yes_no() { # yes_no QUESTION y|n (what Enter means)
    if [ "$2" = y ]; then answer "$1 [Y/n] "; else answer "$1 [y/N] "; fi
    case ${ANSWER:-$2} in [yY]*) return 0 ;; *) return 1 ;; esac
}

# With --check every problem is listed; otherwise the first one stops.
CHECK=0 PROBLEMS=0
good() { say "  ok    $1"; }
problem() { # problem WHAT [WHAT TO DO...]
    if [ "$CHECK" = 0 ]; then die "$@"; fi
    PROBLEMS=$((PROBLEMS + 1))
    say "  --    $1"
    shift
    if [ $# -gt 0 ]; then printf '        %s\n' "$@"; fi
}

# --- the computer ----------------------------------------------------------------

missing_tools() {
    local t
    for t in "$ADB" "$FASTBOOT" curl python3 xz unzip sha256sum; do
        command -v "$t" >/dev/null 2>&1 || printf '%s ' "$t"
    done
}

# The command that installs them, for the usual kinds of Linux.
install_command() {
    if command -v apt-get >/dev/null 2>&1; then
        say "sudo sh -c 'apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y adb fastboot curl python3 xz-utils unzip'"
    elif command -v dnf >/dev/null 2>&1; then
        say "sudo dnf install -y android-tools curl python3 xz unzip"
    elif command -v pacman >/dev/null 2>&1; then
        say "sudo pacman -S --needed --noconfirm android-tools curl python xz unzip"
    elif command -v zypper >/dev/null 2>&1; then
        say "sudo zypper install -y android-tools curl python3 xz unzip"
    fi
}

computer() {
    part "Part 1 of 5: this computer"
    if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
        problem "this needs a computer with Linux (an ordinary PC, 64-bit)." \
            "Windows, Mac and ARM computers do not work for this."
    elif grep -qi microsoft /proc/version 2>/dev/null; then
        problem "this is Linux inside Windows, which cannot reach the phone." \
            "Use a computer that runs Linux itself."
    else
        good "Linux"
    fi
    if [ "$(id -u)" = 0 ]; then
        problem "run this without sudo: it asks for the password when it needs it."
    fi

    local missing cmd
    missing=$(missing_tools)
    if [ -n "$missing" ]; then
        cmd=$(install_command)
        if [ "$CHECK" = 1 ] || [ -z "$cmd" ]; then
            problem "some tools are missing: $missing" \
                "${cmd:-Install them with the software manager of your Linux.}"
        else
            say "Some tools are missing: $missing"
            say "This installs them:"
            say ""
            say "    $cmd"
            say ""
            yes_no "Install them now? It asks for this computer's password." y ||
                die "the tools are needed." "Install them yourself, then run this again."
            sh -c "$cmd" || die "the tools could not be installed."
            missing=$(missing_tools)
            [ -z "$missing" ] || die "still missing: $missing"
        fi
    fi
    [ -n "$missing" ] || good "the tools"

    # the folder's disk, or that of the folder it will be made in
    local d=$DIR free need=$NEED_GB
    while [ ! -d "$d" ]; do d=$(dirname "$d"); done
    if [ -f "$DIR/folio/SHA256SUMS" ] && [ "$need" -gt 10 ]; then need=10; fi
    free=$(df -Pk "$d" | awk 'NR == 2 {print int($4 / 1048576)}')
    if [ "$free" -lt "$need" ]; then
        problem "not enough free space: $free GB, and this needs $need GB."
    else
        good "free space ($free GB)"
    fi
}

# --- the download ------------------------------------------------------------------

# The newest release that has the file: its address, size and sha256.
newest() {
    local page
    page=$(curl -fsSL --retry 3 --max-time 60 "$RELEASES") || return 1
    printf '%s' "$page" | python3 -I -c '
import json, sys
for r in json.load(sys.stdin):
    for a in r.get("assets", []):
        if a["name"] == sys.argv[1]:
            digest = (a.get("digest") or "").removeprefix("sha256:") or "-"
            print(a["browser_download_url"], a["size"], digest)
            raise SystemExit
' "$ZIP"
}

whole() { # whole DIR: an unpacked download, undamaged
    [ -f "$1/install-openduo.sh" ] && [ -f "$1/SHA256SUMS" ] &&
        (cd "$1" && sha256sum -c --quiet --ignore-missing SHA256SUMS) >/dev/null 2>&1
}

download() {
    if [ -f "$HERE/SHA256SUMS" ] && [ -f "$HERE/install-openduo.sh" ]; then
        FOLIO=$HERE # this script came with the download
        if [ "$CHECK" = 1 ]; then good "Folio's files (next to this script)"; return 0; fi
        part "Part 2 of 5: Folio's files"
        say "Checking the files next to this script..."
        whole "$FOLIO" || die "the files next to this script are damaged." "Download them again."
        good "Folio's files"
        return 0
    fi

    local found=unknown url='' size=0 digest=''
    if command -v curl >/dev/null 2>&1 && command -v python3 >/dev/null 2>&1; then
        found=$(newest) || found=offline
    fi
    if [ "$CHECK" = 1 ]; then
        case $found in
        unknown) problem "the download was not looked for: the tools come first." ;;
        offline) problem "could not look for the download: is this computer online?" ;;
        '') problem "there is no ready-made download of Folio yet." ;;
        *) good "the download is there" ;;
        esac
        return 0
    fi

    part "Part 2 of 5: download Folio"
    FOLIO=$DIR/folio
    if [ "$found" != offline ]; then read -r url size digest <<<"$found" || true; fi
    if [ -f "$FOLIO/SHA256SUMS" ] &&
        { [ -z "$digest" ] || [ "$(cat "$DIR/.folio-from" 2>/dev/null)" = "$digest" ]; } && whole "$FOLIO"; then
        good "already here"
        return 0
    fi
    [ "$found" != offline ] || die "could not look for the download." "Is this computer online? Then run this again."
    [ -n "$url" ] || die "there is no ready-made download of Folio yet." "It will be here: https://github.com/$REPO/releases"

    mkdir -p "$DIR"
    local file=$DIR/$ZIP
    if [ -f "$file.part" ] && [ "$(stat -c %s "$file.part")" -ge "$size" ]; then rm -f "$file.part"; fi
    say "Downloading Folio ($((size / 1000000)) MB)..."
    curl -fL --retry 3 --progress-bar -C - -o "$file.part" "$url" ||
        die "the download broke off." "Run this again: it goes on where it stopped."
    if [ "$digest" != - ] && [ "$(sha256sum "$file.part" | cut -c1-64)" != "$digest" ]; then
        rm -f "$file.part"
        die "the download was damaged and has been thrown away." "Run this again."
    fi
    say "Unpacking..."
    rm -rf "$DIR/.unpacking"
    mkdir "$DIR/.unpacking"
    unzip -q "$file.part" -d "$DIR/.unpacking" || die "the download could not be unpacked."
    whole "$DIR/.unpacking/folio" || { rm -f "$file.part"; die "the download is damaged." "Run this again."; }
    rm -rf "$FOLIO"
    mv "$DIR/.unpacking/folio" "$FOLIO"
    rmdir "$DIR/.unpacking"
    rm -f "$file.part" # unpacked and checked
    printf '%s\n' "$digest" >"$DIR/.folio-from"
    good "Folio's files"
}

usb_access() { # Linux lets a user reach a USB phone only with a rule for it
    if [ -f "$RULES" ]; then return 0; fi
    say ""
    say "This computer has to be allowed to talk to the phone over the cable."
    say "It asks for this computer's password."
    sudo sh "$FOLIO/udev-rules.sh" >/dev/null || die "that did not work: without it the phone cannot be reached."
    good "this computer may use the phone (if it is connected: unplug it, plug it in again)"
}

# --- the phone ------------------------------------------------------------------------

# What is connected: MODE is android, fastboot, recovery, locked-out (waits
# for "Allow"), noperm, first-duo, several or none; SERIAL is the phone's.
MODE=none SERIAL=''
look() {
    local line s state n=0 other=''
    MODE=none SERIAL=''
    while IFS= read -r line; do
        read -r s state _ <<<"$line" || true
        case $line in
        '' | 'List of'*) continue ;;
        *'no permissions'*) other=noperm; continue ;;
        *unauthorized*) other=locked-out; continue ;;
        esac
        if printf '%s\n' "$line" | grep -Eq '(device|model|product):(duo2|Surface_Duo_2|surfaceduo2)' ||
            [ "$state" = recovery ]; then
            case $state in
            device) MODE=android ;;
            recovery) MODE=recovery ;;
            *) continue ;;
            esac
            SERIAL=$s n=$((n + 1))
        elif printf '%s\n' "$line" | grep -Eq 'model:Surface_Duo( |$)'; then
            other=first-duo
        fi
    done < <("$ADB" devices -l 2>/dev/null | tr -d '\r')
    while IFS= read -r line; do
        case $line in '') continue ;; *'no permissions'*) other=noperm; continue ;; esac
        s=${line%%[[:space:]]*}
        if fastboot_var "$s" product | grep -Eiq '^(duo2|surfaceduo2|zeta)'; then
            MODE=fastboot SERIAL=$s n=$((n + 1))
        fi
    done < <("$FASTBOOT" devices 2>/dev/null | tr -d '\r')
    if [ "$n" -gt 1 ]; then MODE=several; fi
    if [ "$n" = 0 ] && [ -n "$other" ]; then MODE=$other; fi
}
fastboot_var() { # fastboot_var SERIAL NAME
    timeout 10 "$FASTBOOT" -s "$1" getvar "$2" 2>&1 | tr -d '\r' | sed -n "s/^$2: *//p" | head -n 1 || true
}
on_phone() { "$ADB" -s "$SERIAL" shell "$1" </dev/null 2>/dev/null | tr -d '\r' || true; }

how_to_connect() {
    say "On the phone, in Android:"
    say "  1. Settings > About: tap \"Build number\" seven times."
    say "  2. Settings > Developer options (search for it): switch on"
    say "     \"OEM unlocking\" and \"USB debugging\"."
    say "  3. Connect the phone to this computer with the cable."
    say "  4. The phone asks \"Allow USB debugging?\": tap Allow."
}
hint() { # hint MODE: what to do about it
    case $1 in
    locked-out) say "  The phone is asking \"Allow USB debugging?\". Unlock its screen and tap Allow." ;;
    noperm) say "  The phone is there, but not reachable yet: unplug the cable and plug it in again." ;;
    several) say "  More than one Surface Duo 2 is connected: leave only the one you want." ;;
    esac
}

wait_for() { # wait_for MODE...: until the phone is in one of them
    local end=$((SECONDS + WAIT)) last='' m
    while [ "$SECONDS" -lt "$end" ]; do
        look
        for m in "$@"; do if [ "$MODE" = "$m" ]; then return 0; fi; done
        if [ "$MODE" = first-duo ]; then
            die "this is a first Surface Duo. Folio only runs on the Surface Duo 2."
        fi
        if [ "$MODE" != "$last" ]; then hint "$MODE"; fi
        last=$MODE
        sleep "$POLL"
    done
    die "waited long enough for the phone." "Run this again: it goes on where it was."
}

android_ready() { # the things Android can tell about itself
    local v
    v=$(on_phone 'getprop ro.build.fingerprint')
    case $v in
    */"$LAST_ANDROID"/*) good "Android is up to date ($LAST_ANDROID)" ;;
    *)
        v=$(printf '%s' "$v" | cut -d/ -f4 | cut -d: -f1)
        if [ "$CHECK" = 1 ]; then
            problem "Android is not at its last update: it says ${v:-nothing}, the last is $LAST_ANDROID." \
                "On the phone: Settings > System > System updates, until it finds no more."
        else
            say "Android on this phone is ${v:-an unknown version}, not the last one ($LAST_ANDROID)."
            say "Folio was only ever tried with the last one. To update, on the phone:"
            say "Settings > System > System updates, until it finds no more."
            yes_no "Go on without the update?" n || die "update Android first, then run this again."
        fi
        ;;
    esac
    v=$(on_phone 'dumpsys battery' | sed -n 's/^ *level: *\([0-9]*\).*/\1/p' | head -n 1)
    if [ -n "$v" ] && [ "$v" -lt "$MIN_BATTERY" ]; then
        problem "the phone's battery is at $v %." "Charge it above $MIN_BATTERY %, then run this again."
    else
        good "battery (${v:-unknown} %)"
    fi
    if [ "$(on_phone 'getprop ro.boot.flash.locked')" = 0 ]; then
        good "already unlocked"
    elif [ "$(on_phone 'getprop sys.oem_unlock_allowed')" = 0 ]; then
        if [ "$CHECK" = 1 ]; then
            problem "\"OEM unlocking\" is off." "On the phone: Settings > Developer options > OEM unlocking."
            return 0
        fi
        say "  On the phone: Settings > Developer options: switch on \"OEM unlocking\"."
        local end=$((SECONDS + WAIT))
        while [ "$(on_phone 'getprop sys.oem_unlock_allowed')" = 0 ]; do
            [ "$SECONDS" -lt "$end" ] || die "\"OEM unlocking\" is still off."
            sleep "$POLL"
        done
        good "OEM unlocking"
    else
        good "OEM unlocking"
    fi
}

phone_check() { # --check: one look, nothing is waited for
    if [ -n "$(missing_tools)" ]; then
        problem "the phone was not looked at: the tools come first."
        return 0
    fi
    look
    case $MODE in
    android) good "a Surface Duo 2, in Android"; android_ready ;;
    fastboot | recovery) good "a Surface Duo 2, in its start-up menu or recovery" ;;
    first-duo) problem "this is a first Surface Duo. Folio only runs on the Surface Duo 2." ;;
    none)
        problem "no phone found."
        how_to_connect | sed 's/^/        /'
        ;;
    *) problem "the phone is not reachable yet."; hint "$MODE" ;;
    esac
}

phone() {
    part "Part 3 of 5: the phone"
    look
    if [ "$MODE" = none ]; then
        # erased by this script already: Android is new, its settings are off
        if [ -f "$DIR/.unlocking" ]; then buttons; else how_to_connect; fi
    fi
    say "Looking for the phone..."
    wait_for android fastboot recovery
    good "a Surface Duo 2"
    if [ "$MODE" = fastboot ] && ! unlocked && [ ! -f "$DIR/.unlocking" ]; then
        say "It is still locked. Starting Android first, to look at it and save your files..."
        "$FASTBOOT" -s "$SERIAL" reboot >/dev/null 2>&1 || true
        how_to_connect
        wait_for android
    fi
    if [ "$MODE" = android ]; then android_ready; fi
}

# --- your files -------------------------------------------------------------------------

# The files and the bytes of a list of sizes, one a line, that ends in "end".
tally() { awk '$1 == "end" {e = 1; next} {n++; s += $1} END {if (e) print n + 0, s + 0}'; }

# Every file on the phone against the copy: what apps keep to themselves
# (Android/data, Android/obb) aside, it has to be there, whole.
all_copied() { # all_copied DIR: the copy
    local n=0 bytes=0 have=0 have_bytes=0 counted
    counted=$(on_phone 'find /sdcard/ -type f ! -path "/sdcard/Android/data/*" ! -path "/sdcard/Android/obb/*" -exec stat -c %s {} + 2>/dev/null; echo end' | tally)
    [ -n "$counted" ] || return 1 # the phone did not answer to the end
    read -r n bytes <<<"$counted"
    read -r have have_bytes <<<"$({
        find "$1" -type f ! -path "$1/Android/data/*" ! -path "$1/Android/obb/*" -printf '%s\n'
        echo end
    } | tally)"
    say "  on the phone: $n files; in the copy: $have"
    [ "$have" -ge "$n" ] && [ "$have_bytes" -ge "$bytes" ]
}

save_files() {
    local to=$DIR/my-files used free
    mkdir -p "$to/sdcard"
    chmod 700 "$to" # photos and messages: the owner's only
    say ""
    say "Everything on the phone will be erased. This can copy your photos, videos,"
    say "downloads and documents to this computer first, and a readable list of your"
    say "contacts, messages and calls. It cannot copy what apps keep to themselves"
    say "(chats, for example): use the app's own backup for that."
    if ! yes_no "Copy them now?" y; then
        yes_no "Nothing is copied, and it will all be gone. Is that right?" n || die "nothing was changed."
        return 0
    fi
    used=$(on_phone 'du -sk /sdcard' | awk '{print int($1 / 1048576) + 1}' | tail -n 1)
    free=$(df -Pk "$DIR" | awk 'NR == 2 {print int($4 / 1048576)}')
    if [ -n "$used" ] && [ $((used + FOLIO_LEFT_GB)) -gt "$free" ]; then
        die "your files need $used GB, and Folio $FOLIO_LEFT_GB GB more; this computer has $free GB free." \
            "Make room, or use --folder with a bigger disk, then run this again."
    fi
    say "Copying about ${used:-?} GB to $to ..."
    ADB_SERIAL=$SERIAL bash "$FOLIO/backup-userdata.sh" "$to" |
        sed -n 's|^[0-9:]* pull /sdcard/|  |p' || true
    chmod 700 "$to" # the copying opens it to the group
    if ! all_copied "$to/sdcard"; then
        say ""
        say "Careful: not everything was copied. What went wrong is in $to/backup.log"
        yes_no "Go on anyway? What was not copied will be gone." n ||
            die "not everything was copied, so nothing was erased." "Run this again to copy the rest."
    else
        good "everything is copied"
        say "  Have a look at it before you go on: $to/sdcard"
    fi
}

# --- unlock --------------------------------------------------------------------------------

unlocked() { [ "$(fastboot_var "$SERIAL" unlocked)" = yes ]; }
# In fastboot, whether it answers or not: it may not, while it asks.
in_fastboot() { "$FASTBOOT" devices 2>/dev/null | awk '{print $1}' | grep -qxF -e "$1"; }

restart_once() { # an Android update is finished only by the start after it
    say ""
    say "Restarting the phone once, so that Android finishes its last update..."
    local s=$SERIAL end=$((SECONDS + 60))
    "$ADB" -s "$s" reboot
    while "$ADB" devices 2>/dev/null | awk '{print $1}' | grep -qxF -e "$s"; do # going down
        [ "$SECONDS" -lt "$end" ] || die "the phone does not restart." "Restart it yourself, then run this again."
        sleep "$POLL"
    done
    end=$((SECONDS + WAIT))
    while [ "$SECONDS" -lt "$end" ]; do
        look
        if [ "$MODE" = android ] && [ "$SERIAL" = "$s" ] &&
            [ "$(on_phone 'getprop sys.boot_completed')" = 1 ]; then
            good "restarted"
            return 0
        fi
        sleep "$POLL"
    done
    die "the phone did not come back." "Run this again when Android is up."
}

buttons() {
    say "Bring the phone to its start-up menu, with the buttons:"
    say "  1. Hold Power for about 20 seconds, until the phone vibrates. Let go."
    say "  2. Hold only Volume Down until the menu shows."
    say "Never hold both volume buttons together. Leave the cable connected."
}

unlock() {
    if [ "$MODE" = recovery ]; then return 0; fi # only an unlocked phone starts it
    if [ "$MODE" = android ] && [ "$(on_phone 'getprop ro.boot.flash.locked')" = 0 ]; then return 0; fi
    if [ "$MODE" = fastboot ] && unlocked; then return 0; fi

    part "Part 4 of 5: unlock the phone (this erases it)"
    local how s end since
    while :; do
        say "The next step ERASES EVERYTHING on the phone. What is not copied is gone for good."
        answer "Type ERASE (in capitals) to go on: "
        [ "$ANSWER" = ERASE ] || die "nothing was erased."
        if [ "$MODE" = android ]; then
            restart_once
            "$ADB" -s "$SERIAL" reboot bootloader
            wait_for fastboot
        fi
        if ! how=$("$FASTBOOT" -s "$SERIAL" flashing unlock 2>&1); then
            case $how in
            *'not allowed'*) die "the phone does not allow it: \"OEM unlocking\" is off." \
                "Start Android (hold Power), switch it on in Developer options, run this again." ;;
            *) die "the phone did not accept it." "$how" ;;
            esac
        fi
        : >"$DIR/.unlocking"
        say ""
        say "Look at the phone now. Choose UNLOCK with the volume buttons, then press Power."
        say "The phone erases itself and starts Android as if it were new."
        say ""
        say "When you see Android's welcome, do not set it up."
        buttons
        say "Waiting for the phone..."
        # It leaves the menu when the choice is made; only then does it count.
        s=$SERIAL end=$((SECONDS + WAIT)) since=$SECONDS
        while in_fastboot "$s"; do
            if [ $((SECONDS - since)) -ge 60 ] && unlocked; then break; fi
            [ "$SECONDS" -lt "$end" ] || die "no choice was made on the phone." "Run this again."
            sleep "$POLL"
        done
        wait_for fastboot
        if unlocked; then
            good "unlocked"
            rm -f "$DIR/.unlocking"
            return 0
        fi
        say ""
        say "The phone is still locked: UNLOCK was not chosen. Once more, then."
        say ""
    done
}

# --- main ------------------------------------------------------------------------------------

main() {
    DIR=$HOME/Folio-for-Surface-Duo-2 FOLIO='' FOLIO_LEFT_GB=$((NEED_GB < 10 ? NEED_GB : 10))
    local reinstall=()
    while [ $# -gt 0 ]; do
        case $1 in
        --check) CHECK=1; shift ;;
        --folder) DIR=${2:?}; shift 2 ;;
        --reinstall) reinstall=(--reinstall); shift ;;
        -h | --help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown option $1 (--help)" ;;
        esac
    done
    case $DIR in /*) ;; *) DIR=$PWD/$DIR ;; esac
    trap 'printf "\nStopped. Run this again to go on.\n" >&2; exit 130' INT TERM

    if [ "$CHECK" = 1 ]; then
        say "Only looking: nothing is installed, downloaded or changed."
        computer
        download
        phone_check
        say ""
        if [ "$PROBLEMS" = 0 ]; then
            say "Ready. To install Folio: bash install-folio.sh"
            return 0
        fi
        say "Not ready yet: $PROBLEMS to look after (the lines with --)."
        return 1
    fi

    say "This puts Folio on a Surface Duo 2, in place of Android."
    say ""
    say "  - EVERYTHING on the phone is erased."
    say "  - Do not do this to your only phone. Calls need a 2G network, and many"
    say "    places have none left: then no calls at all, emergency calls included."
    say "  - The fingerprint reader, tap-to-pay and most banking apps do not work."
    say "  - It is an experiment. Going back to Android is possible, but not easy."
    say ""
    say "You can stop at any time with Ctrl-C and run this again later."
    say "The whole story: $GUIDE"
    say ""
    yes_no "Go on?" n || die "nothing was changed."

    computer
    download
    usb_access
    phone
    if [ "$MODE" = android ] && [ "$(on_phone 'getprop ro.boot.flash.locked')" != 0 ]; then
        mkdir -p "$DIR"
        save_files
    fi
    unlock

    part "Part 5 of 5: put Folio on it"
    say "First the parts of your phone that exist nowhere else are saved. Then it"
    say "shows what it will do, and waits for you to type yes. Do not touch the cable."
    mkdir -p "$DIR"
    bash "$FOLIO/install-openduo.sh" --images "$FOLIO" --backup "$DIR/phone-backup" \
        --serial "$SERIAL" "${reinstall[@]}" ||
        die "the install did not finish. The reason is above." \
            "Run this again: it goes on where it was." "Help: $GUIDE"

    say ""
    say "=== Done"
    say ""
    say "Leave the phone alone until you see a page to write on and the clock."
    say "Touch does nothing before that."
    say ""
    say "One thing left: copy this folder to a USB stick or another computer."
    say "    $DIR/phone-backup"
    say "Without it there is no way back to Android. Never share it: it holds your"
    say "phone's own identity numbers."
}

# Piped into bash, the questions would be answered by the script's own text.
if [ -z "${BASH_SOURCE[0]:-}" ]; then
    die "download this script first, then run: bash install-folio.sh" "$GUIDE"
fi
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
main "$@"
