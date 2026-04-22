#!/bin/bash
# GaussInfra 测试脚本
# 用法: bash scripts/test_gaussinfra.sh [选项]
#
# 选项:
#   build      仅编译项目
#   test       运行所有测试
#   smoke      运行快速冒烟测试
#   clean      清理构建产物
#   help       显示帮助信息

set -e

# 配置
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
export PROTOC="$HOME/.local/bin/protoc"
PROJECT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_DIR"

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

log_info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

show_help() {
    echo "GaussInfra 测试脚本"
    echo ""
    echo "用法: $0 [选项]"
    echo ""
    echo "选项:"
    echo "  build      仅编译项目 (cargo build)"
    echo "  test       运行所有测试 (cargo test)"
    echo "  smoke      运行快速冒烟测试 (仅 smoke_ingest_and_query)"
    echo "  clean      清理构建产物"
    echo "  help       显示此帮助信息"
    echo ""
    echo "示例:"
    echo "  $0 build   # 编译项目"
    echo "  $0 test    # 运行所有测试"
    echo "  $0 smoke   # 运行冒烟测试"
}

# 检查 protoc
check_protoc() {
    if ! command -v protoc &> /dev/null; then
        log_warn "protoc 未找到，正在安装..."
        install_protoc
    else
        log_info "protoc 已安装: $(protoc --version)"
    fi
}

# 安装 protoc
install_protoc() {
    local PROTOC_VERSION="25.1"
    local INSTALL_DIR="$HOME/.local"
    mkdir -p "$INSTALL_DIR"

    cd /tmp
    rm -f protoc-*.zip protoc-*.tar.gz
    curl -LO "https://github.com/protocolbuffers/protobuf/releases/download/v${PROTOC_VERSION}/protoc-${PROTOC_VERSION}-linux-x86_64.zip"
    python3 -c "import zipfile; zipfile.ZipFile('protoc-${PROTOC_VERSION}-linux-x86_64.zip').extractall('/tmp/protobuf_tmp')"
    mv /tmp/protobuf_tmp/* "$INSTALL_DIR/"
    rm -rf protoc-*.zip protobuf_tmp

    export PATH="$INSTALL_DIR/bin:$PATH"
    export PROTOC="$INSTALL_DIR/bin/protoc"
    log_info "protoc 安装完成: $(protoc --version)"
}

# 编译项目
cmd_build() {
    log_info "编译 gaussinfra-framework..."
    cargo build -p gaussinfra-framework
    log_info "编译完成!"
}

# 运行所有测试
cmd_test() {
    log_info "运行所有测试..."
    cargo test -p gaussinfra-framework -- --test-threads=1
    log_info "测试完成!"
}

# 运行冒烟测试
cmd_smoke() {
    log_info "运行冒烟测试..."
    cargo test -p gaussinfra-framework smoke_ingest_and_query -- --test-threads=1
    log_info "冒烟测试通过!"
}

# 清理
cmd_clean() {
    log_info "清理构建产物..."
    cargo clean
    log_info "清理完成!"
}

# 主逻辑
check_protoc

case "${1:-help}" in
    build)
        cmd_build
        ;;
    test)
        cmd_test
        ;;
    smoke)
        cmd_smoke
        ;;
    clean)
        cmd_clean
        ;;
    help|--help|-h)
        show_help
        ;;
    *)
        log_error "未知选项: $1"
        echo ""
        show_help
        exit 1
        ;;
esac
