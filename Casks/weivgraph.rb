cask "weivgraph" do
  version "0.4.1"
  sha256 :no_check

  url "https://github.com/Eshtiaq-a/weivgraph/releases/download/v#{version}/WeivGraph_#{version}_universal.dmg",
      verified: "github.com/Eshtiaq-a/weivgraph/"
  name "WeivGraph"
  desc "Local-first visual knowledge graph workspace for macOS with offline ML & Apple Vision OCR"
  homepage "https://github.com/Eshtiaq-a/weivgraph"

  depends_on macos: ">= :ventura"

  app "WeivGraph.app"

  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/WeivGraph.app"],
                   sudo: false
  end

  zap trash: [
    "~/Library/Application Support/com.weivgraph.app",
    "~/Library/Caches/com.weivgraph.app",
    "~/Library/Preferences/com.weivgraph.app.plist",
    "~/Library/Saved Application State/com.weivgraph.app.savedState",
  ]
end
