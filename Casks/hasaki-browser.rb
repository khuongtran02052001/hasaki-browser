# Template only. tools/release.py substitutes both verified macOS ZIP digests.
cask "hasaki-browser" do
  arch arm: "arm64", intel: "x86_64"

  version "@VERSION@"
  sha256 arm:   "@ARM64_SHA256@",
         intel: "@X86_64_SHA256@"

  url "https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v#{version}/Hasaki-#{version}-macOS-#{arch}.zip"
  name "Hasaki Browser"
  desc "Native browser for frontend development"
  homepage "https://github.com/khuongtran02052001/hasaki-browser"
  depends_on macos: ">= :sonoma"

  app "Hasaki Browser.app"
end
