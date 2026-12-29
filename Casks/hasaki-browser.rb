cask "hasaki-browser" do
  arch arm: "arm64", intel: "x86_64"

  version "1.2.3"
  sha256 arm:   "73935f6fd7ec301c2607974bf07765802f2c811c4258f0576e24bbda43c488c2",
         intel: "7f9cc24067b0b9a494077d0adbf5a9eaa49f55a30ed6d75f635f7e561d2def91"

  url "https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v#{version}/Hasaki-#{version}-macOS-#{arch}.zip"
  name "Hasaki Browser"
  desc "Native browser for frontend development"
  homepage "https://github.com/khuongtran02052001/hasaki-browser"
  depends_on macos: :sonoma

  app "Hasaki Browser.app"
end
