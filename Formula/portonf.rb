class Portonf < Formula
  desc "Cross-platform Rust TUI to inspect active ports, detect developer projects, and safely stop processes"
  homepage "https://github.com/eemirhanzeyrek/portonf"
  url "https://github.com/eemirhanzeyrek/portonf/archive/refs/tags/v0.5.0.tar.gz"
  license "MIT"
  head "https://github.com/eemirhanzeyrek/portonf.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "portonf", shell_output("#{bin}/portonf --version")
  end
end
