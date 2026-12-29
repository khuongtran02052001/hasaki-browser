cask "hasaki-browser" do
  arch arm: "arm64", intel: "x86_64"

  version "1.2.4"
  sha256 arm:   "b10caa952f79f0aa437c6018665d82a576a910fa1e12942ba0a224a227e84aa8",
         intel: "b1413df1a2d7551e760769e144cb6289b75d3f55811b4706df3fa0ee4b3c1894"

  url "https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v#{version}/Hasaki-#{version}-macOS-#{arch}.zip"
  name "Hasaki Browser"
  desc "Native browser for frontend development"
  homepage "https://github.com/khuongtran02052001/hasaki-browser"
  depends_on macos: :sonoma

  app "Hasaki Browser.app"
end
