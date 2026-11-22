#!/bin/bash
# Guilty Gear -Strive- (Microsoft Store) on Linux with Xodus. Usage:
#   ./strive.sh prepare   → unpacks the downloaded .msixvc into the game folder (once, ~32 GB)
#   ./strive.sh play      → starts xodus-service and launches the game with Xodus' Wine
#
# Paths (override with environment variables):
#   STRIVE_DIR        where the .msixvc, the unpacked game, the Wine prefix and the logs live (required)
#   XODUS_WINE        Wine binary built from Xodus' Wine (default: ../xodus-wine/dist/bin/wine)
#   XGAMERUNTIME_DLL  xgameruntime.dll from the C++ port (default: ../xgameruntime-strive-fork/build/windows-x64/bin/xgameruntime.dll)
#   PROTON_MEDIA      Proton's share/media folder, for the blank video/audio fallbacks
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
X=$HERE/target/release
W=${XODUS_WINE:-$HERE/../xodus-wine/dist/bin/wine}
DLL=${XGAMERUNTIME_DLL:-$HERE/../xgameruntime-strive-fork/build/windows-x64/bin/xgameruntime.dll}
BASE=${STRIVE_DIR:?set STRIVE_DIR to the folder for the game files}
MSIXVC=$BASE/asw-akiyama.GUILTYGEARSTRIVE_1.3.6.0_x64__krnzms20jbb38.msixvc
GAME=$BASE/strive
LOG=$BASE/strive_$(date +%Y%m%d_%H%M%S).log

case "$1" in
  prepare)
    "$X/xodus-cli" streaming "file://$MSIXVC" "$GAME" 2>&1 | tee "$LOG"
    ;;
  play)
    # When launched from an app launcher there is no terminal: problems are reported as notifications
    if [ ! -d "$GAME" ]; then
      notify-send "Guilty Gear -Strive-" "Game not found in $GAME (run ./strive.sh prepare first)"; exit 1
    fi
    if pgrep -x RED-WinGDK-Ship >/dev/null; then
      notify-send "Guilty Gear -Strive-" "The game is already running"; exit 0
    fi
    export WINEPREFIX=$BASE/pfx
    export WINEDLLOVERRIDES="mscoree=;mshtml=;d3d11,dxgi,d3d10core,d3d9,d3d12,d3d12core=n,b;xgameruntime=n"
    export WINEDEBUG=${WINEDEBUG:-err+all,warn+module,fixme-combase,fixme-event}
    export DXVK_LOG_LEVEL=info
    export XODUS_TITLE_ID=700fe2b1
    export XODUS_SKU_STORE_ID=9MZDL6L34KF20010   # base game SKU (XStoreQueryGameLicense)
    # Online: the game's MSA AppId (from MicrosoftGame.config) so xodus-service can do SISU and get XSTS tokens
    export XODUS_MSA_APP_ID=0000000040925F8D
    export XODUS_SOCKET="${XDG_RUNTIME_DIR:-/run/user/$UID}/xodus.sock"
    # Videos: Xodus' winegstreamer ships Proton's media converter and fails without these variables.
    # If a video can't be decoded it plays a black one (like Proton) and the game goes on.
    PM=${PROTON_MEDIA:-"$HOME/.local/share/Steam/steamapps/common/Proton - Experimental/files/share/media"}
    mkdir -p "$BASE/media"
    export MEDIACONV_BLANK_VIDEO_FILE="$PM/blank.mkv"
    export MEDIACONV_BLANK_AUDIO_FILE="$PM/blank.ptna"
    export MEDIACONV_VIDEO_TRANSCODED_FILE="$BASE/media/transcoded_video.foz"
    export MEDIACONV_AUDIO_TRANSCODED_FILE="$BASE/media/transcoded_audio.foz"
    export MEDIACONV_VIDEO_DUMP_FILE="$BASE/media/video.foz"
    export MEDIACONV_AUDIO_DUMP_FILE="$BASE/media/audiov2.foz"
    # Windowed mode: WINDOW=1600x900 ./strive.sh play → the game runs inside a Wine virtual desktop.
    # Without WINDOW, fullscreen.
    if [ -n "$WINDOW" ]; then
      "$W" reg add 'HKCU\Software\Wine\Explorer' /v Desktop /d Strive /f >/dev/null 2>&1
      "$W" reg add 'HKCU\Software\Wine\Explorer\Desktops' /v Strive /d "$WINDOW" /f >/dev/null 2>&1
    else
      "$W" reg delete 'HKCU\Software\Wine\Explorer' /v Desktop /f >/dev/null 2>&1 || true
    fi
    # First run: create the Wine prefix
    [ -d "$WINEPREFIX/drive_c/windows/system32" ] || "$W" wineboot --init
    # The game only looks for xgameruntime.dll in system32
    cp "$DLL" "$WINEPREFIX/drive_c/windows/system32/xgameruntime.dll"
    pgrep -x xodus-service >/dev/null || rm -f "$XODUS_SOCKET"   # stale socket from a previous run
    XODUS_LOG=${XODUS_LOG:-info} "$X/xodus-service" > "$BASE/xodus-service.log" 2>&1 &
    SVC=$!
    trap 'kill $SVC 2>/dev/null' EXIT
    sleep 2
    "$X/xodus-cli" run "$GAME" "$W" 2>&1 | tee "$LOG"
    ;;
  *)
    echo "usage: $0 prepare|play"; exit 1 ;;
esac
echo "log: $LOG"
