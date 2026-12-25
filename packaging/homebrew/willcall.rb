class Willcall < Formula
  desc "Practice bets at real prices, for you and your agents"
  homepage "https://github.com/af0nx/willcall-app"
  version "0.2.1"
  license :cannot_represent # PolyForm Shield 1.0.0

  on_macos do
    url "https://github.com/af0nx/willcall-app/releases/download/v0.2.1/willcall-mac.zip"
    sha256 "0000000000000000000000000000000000000000000000000000000000000000" # mac
  end

  on_linux do
    depends_on arch: :x86_64
    url "https://github.com/af0nx/willcall-app/releases/download/v0.2.1/willcall-linux-x86_64.tar.gz"
    sha256 "0000000000000000000000000000000000000000000000000000000000000000" # linux
  end

  def install
    if OS.mac?
      (prefix/"Willcall.app").install Dir["*"]
      bin.install_symlink prefix/"Willcall.app/Contents/MacOS/willcall"
    else
      bin.install "willcall"
      pkgshare.install "licenses"
    end
  end

  def caveats
    <<~EOS
      To open it, type: willcall
      It stays open until you press Quit Willcall at the bottom of its page.
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/willcall --version")
  end
end
