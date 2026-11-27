{
  description = "DubCast - Tauri v2 Anime Dubbing Browser with Discord Multitrack Voice Recording";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in
    {
      devShells = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          libraries = with pkgs; [
            webkitgtk_4_1
            gtk3
            libsoup_3
            glib
            glib-networking
            cacert
            gst_all_1.gstreamer
            gst_all_1.gst-plugins-base
            gst_all_1.gst-plugins-good
            gst_all_1.gst-plugins-bad
            gst_all_1.gst-plugins-ugly
            gst_all_1.gst-libav
            cairo
            pango
            gdk-pixbuf
            librsvg
            atk
            at-spi2-atk
            harfbuzz
            openssl
            dbus
            pipewire
            alsa-lib
            libopus
            libx11
            libxcb
            libxrandr
            libxi
            libgbm
            libglvnd
            libdrm
            wayland
            xz
            bzip2
          ];
          gstPluginsPath = pkgs.lib.makeSearchPath "lib/gstreamer-1.0" (with pkgs.gst_all_1; [
            gstreamer
            gst-plugins-base
            gst-plugins-good
            gst-plugins-bad
            gst-plugins-ugly
            gst-libav
          ]);
          xdgDataDirs = pkgs.lib.concatStringsSep ":" [
            "${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}"
            "${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}"
            "${pkgs.hicolor-icon-theme}/share"
            "${pkgs.adwaita-icon-theme}/share"
          ];
        in
        {
          default = pkgs.mkShell {
            nativeBuildInputs = with pkgs; [
              pkg-config
              gobject-introspection
              cmake
              clang
              llvmPackages.libclang
              wrapGAppsHook4
              rustc
              cargo
              clippy
              rustfmt
              nodejs
              pnpm
              ffmpeg
            ];

            buildInputs = libraries ++ [
              pkgs.gsettings-desktop-schemas
              pkgs.hicolor-icon-theme
              pkgs.adwaita-icon-theme
            ];

            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;
            SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
            NIX_SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
            GST_PLUGIN_SYSTEM_PATH_1_0 = gstPluginsPath;
            WEBKIT_DISABLE_DMABUF_RENDERER = "1";

            shellHook = ''
              export GIO_EXTRA_MODULES="${pkgs.glib-networking}/lib/gio/modules''${GIO_EXTRA_MODULES:+:$GIO_EXTRA_MODULES}"
              export XDG_DATA_DIRS="${xdgDataDirs}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
              export GST_PLUGIN_FEATURE_RANK="''${GST_PLUGIN_FEATURE_RANK:-nvh264dec:NONE,nvh265dec:NONE,nvav1dec:NONE,nvvp8dec:NONE,nvvp9dec:NONE,nvmpeg2videodec:NONE,nvmpeg4videodec:NONE,nvmpegvideodec:NONE,nvjpegdec:NONE}"
            '';
          };
        });
    };
}
