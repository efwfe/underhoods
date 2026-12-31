class Underhoods < Formula
  desc "Collect, classify, and analyze open-source GitHub project designs from the CLI"
  homepage "https://github.com/efwfe/underhoods"
  version "0.6.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-aarch64-apple-darwin.tar.gz"
      sha256 "0e7739ad5afcbc266cadd01999b7e32e822891c1e528fdb3c3e3d153b2ee420c"
    else
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-x86_64-apple-darwin.tar.gz"
      sha256 "73771fccf35ffba073bed8c5a42def4f9e7c46d2107d1e414a08d4bf3a264136"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "e3cc53dd7b9fdcd7ded23b6381adab9cb8f30e55afb8142dfdd821acc01b7a12"
    else
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a66b8174aeea6b3a1e8429ef01e80069b860ab0625786e3a8db079beb0a8505a"
    end
  end

  def install
    bin.install "uh"
    bin.install_symlink "uh" => "underhoods"
  end

  def caveats
    <<~EOS
      Run `uh setup` to initialize ~/.underhoods and install cross-agent skills.
      Run `uh mcp --install` if you also want read-only MCP config for detected agents.
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/uh --version")
  end
end
