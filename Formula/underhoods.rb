class Underhoods < Formula
  desc "Collect, classify, and analyze open-source GitHub project designs from the CLI"
  homepage "https://github.com/efwfe/underhoods"
  version "0.5.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-aarch64-apple-darwin.tar.gz"
      sha256 "c0fece7cef49c6380ada8bee1c9c15eb4baaa4d487228394554ff5d18d3a7a42"
    else
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-x86_64-apple-darwin.tar.gz"
      sha256 "7928baaa9492ba0279e07fe658925f58c0f25e01001e37b7b91cf9ad79128c92"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "fce5bc3f7fe8cdb1b8908d02a10b2f00e5d97d17afdde2e93a008bf79259849d"
    else
      url "https://github.com/efwfe/underhoods/releases/download/v#{version}/uh-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "8ebb24b6b27ea5a4395593b32b44a121139ddde85dfec39f993598e4b3c010f7"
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
