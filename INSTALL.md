# Installing Guilty Gear -Strive- (Microsoft Store) with this fork

You need to own the game on the Microsoft Store / Game Pass with your Microsoft account, about 70 GB free
(32 GB package + 32 GB unpacked game), and some experience building software on Linux.
Tested on an Arch-based distro with an NVIDIA GPU. Other setups may need adjustments.

You will build three things, side by side in the same folder:

```
some-folder/
├── xodus-strive-fork/          ← this repo (Rust: login, download, token service, launcher)
├── xgameruntime-strive-fork/   ← the C++ xgameruntime.dll the game talks to
└── xodus-wine/                 ← Xodus' Wine
```

## 1. Xodus' Wine

```sh
git clone -b bleeding-edge https://github.com/xodus-gaming/wine.git xodus-wine
cd xodus-wine
git submodule update --init
git apply ../xodus-strive-fork/patches/wine_winedmo.diff   # only needed with FFmpeg 9 or newer
mkdir build64 && cd build64
../configure --enable-archs=x86_64 --prefix="$PWD/../dist" --disable-tests --without-opencl
make -j"$(nproc)" && make install
```

Install Wine's usual build dependencies first (on Arch, the `makedepends` of the `wine` package), including the
FFmpeg and GStreamer development files. This is the slowest step. The `server/` headers are regenerated
during the build, so `git status` showing them as modified is expected.

## 2. Xodus (this repo)

```sh
git clone https://github.com/08006661920/xodus-strive-fork.git
cd xodus-strive-fork
cargo build --release
```

Needs a recent Rust toolchain. The login window uses WebKitGTK (see the upstream README section about `wry`).

## 3. xgameruntime.dll

```sh
git clone --recurse-submodules https://github.com/08006661920/xgameruntime-strive-fork.git
cd xgameruntime-strive-fork
cmake --preset win64 -DWIDL="$PWD/../xodus-wine/build64/tools/widl/widl"
cmake --build build/windows-x64
```

Needs `cmake`, `ninja` and the MinGW-w64 cross compiler (`x86_64-w64-mingw32-gcc`/`g++`, package `mingw-w64-gcc`
on Arch). `widl` comes from the Wine build of step 1. The result is `build/windows-x64/bin/xgameruntime.dll`.

## 4. Log in and download the game

```sh
cd xodus-strive-fork
CLI="$PWD/target/release/xodus-cli"
"$CLI" login
export STRIVE_DIR=~/Games/strive        # where the game files will live
mkdir -p "$STRIVE_DIR" && cd "$STRIVE_DIR"
"$CLI" download 9MZDL6L34KF2            # saves into the current folder
```

`login` opens a Microsoft sign-in window. `download` lists the package files: select the `.msixvc`
(`asw-akiyama.GUILTYGEARSTRIVE_..._x64__krnzms20jbb38.msixvc`) with the space bar and press Enter.
`strive.sh` expects version `1.3.6.0`; if the Store serves a newer one, update the `MSIXVC=` line in `strive.sh`.

## 5. Unpack and play

```sh
export STRIVE_DIR=~/Games/strive        # same folder as in step 4
cd xodus-strive-fork
./strive.sh prepare                     # unpacks the game into $STRIVE_DIR/strive (once)
./strive.sh play
```

`play` starts `xodus-service` (which hands the game your Xbox tokens, XUID and gamertag), copies the DLL into the
Wine prefix and launches the game. Logs go to `$STRIVE_DIR`. On the title screen, press **U** to continue
(same as on Windows).

Optional:
- `WINDOW=1600x900 ./strive.sh play` runs the game in a window instead of fullscreen.
- The intro videos use Proton's media converter files. With Steam's **Proton - Experimental** installed they are
  found automatically; otherwise set `PROTON_MEDIA` to a Proton `files/share/media` folder. Without them, videos may
  fail to play.

## If something goes wrong

- `$STRIVE_DIR/strive_*.log` is the game/Wine log, `$STRIVE_DIR/xodus-service.log` is the token service log.
- `XODUS_LOG=debug ./strive.sh play` makes the service more verbose.
- This is an unofficial fork: please don't report its problems to the Xodus team.
