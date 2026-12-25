class @class@ < Formula
  desc "Practice bets at real prices, for you and your agents"
  homepage "@github@"
  version "@version@"
  license :cannot_represent # PolyForm Shield 1.0.0

  on_macos do
    url "@github@/releases/download/v@version@/@mac@"
    sha256 "@mac.sha256@"
  end

  on_linux do
    depends_on arch: :x86_64
    url "@github@/releases/download/v@version@/@linux@"
    sha256 "@linux.sha256@"
  end

  def install
    if OS.mac?
      (prefix/"@title@.app").install Dir["*"]
      bin.install_symlink prefix/"@title@.app/Contents/MacOS/@id@"
    else
      bin.install "@id@"
      pkgshare.install "licenses"
    end
  end

  def caveats
    <<~EOS
      To open it, type: @id@
      It stays open until you press Quit @title@ at the bottom of its page.
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/@id@ --version")
  end
end
