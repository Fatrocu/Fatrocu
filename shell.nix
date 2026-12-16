{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  packages = with pkgs; [
    cargo rustc rustfmt clippy pkg-config poppler-utils
    (tesseract.override { enableLanguages = [ "eng" "tur" ]; })
  ];
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
    stdenv.cc.cc.lib zlib glib libGL libxkbcommon wayland vulkan-loader
    libx11 libxcursor libxi libxrandr libxinerama libxcb libxext libxrender libxfixes
  ]);
}
