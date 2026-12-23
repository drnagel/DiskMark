# Updated by .github/workflows/release.yml on every release (scripts/update-cask.sh).
cask "diskmark" do
  version "0.4.0"
  sha256 "12cb38e418bcde64ab64795f130aa76293023b114f56f5663f7a113ae92cf44e"

  url "https://github.com/drnagel/DiskMark/releases/download/v#{version}/DiskMark.zip"
  name "DiskMark"
  desc "Disk benchmark inspired by CrystalDiskMark"
  homepage "https://github.com/drnagel/DiskMark"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: :ventura

  app "DiskMark.app"

  zap trash: [
    "~/Library/Application Support/DiskMark",
    "~/Library/Preferences/io.github.drnagel.DiskMark.plist",
  ]

  caveats <<~EOS
    DiskMark is not notarized by Apple. If macOS refuses to open it, run:
      xattr -dr com.apple.quarantine #{appdir}/DiskMark.app
  EOS
end
