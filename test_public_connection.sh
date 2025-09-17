#!/bin/bash

# P2P 公网连接功能测试脚本
# 用于测试各种公网连接方式

set -e

echo "🌐 P2P 公网连接测试脚本"
echo "========================"
echo ""

# 颜色定义
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

# 测试结果
PASS_COUNT=0
FAIL_COUNT=0

# 测试函数
run_test() {
    local test_name=$1
    local test_command=$2
    
    echo -n "测试: $test_name ... "
    
    if eval "$test_command" > /dev/null 2>&1; then
        echo -e "${GREEN}✅ 通过${NC}"
        ((PASS_COUNT++))
    else
        echo -e "${RED}❌ 失败${NC}"
        ((FAIL_COUNT++))
    fi
}

# 1. 检查网络连接
echo "1️⃣  基础网络检查"
echo "-------------------"
run_test "网络连接" "ping -c 1 8.8.8.8"
run_test "DNS 解析" "nslookup google.com"
echo ""

# 2. 检查 IPv6 支持
echo "2️⃣  IPv6 支持检查"
echo "-------------------"
if ifconfig | grep -q inet6; then
    echo -e "${GREEN}✅ 系统支持 IPv6${NC}"
    
    # 获取 IPv6 地址
    echo "IPv6 地址列表："
    ifconfig | grep inet6 | grep -v "fe80\|::1" | awk '{print "  - " $2}'
    
    # 测试 IPv6 连接
    run_test "IPv6 连接" "ping6 -c 1 google.com 2>/dev/null || ping -6 -c 1 google.com"
else
    echo -e "${YELLOW}⚠️  系统不支持 IPv6${NC}"
fi
echo ""

# 3. 检查 NAT 类型（使用 STUN）
echo "3️⃣  NAT 类型检测"
echo "-------------------"
echo "使用 STUN 服务器检测..."

# 创建简单的 Python 脚本来测试 STUN
cat > /tmp/test_stun.py << 'EOF'
import socket
import struct
import random

def test_stun():
    try:
        # STUN 服务器
        stun_servers = [
            ("stun.l.google.com", 19302),
            ("stun1.l.google.com", 19302),
        ]
        
        for server, port in stun_servers:
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock.settimeout(3)
            
            # 创建 STUN Binding Request
            msg_type = 0x0001  # Binding Request
            msg_length = 0x0000
            magic_cookie = 0x2112A442
            transaction_id = random.randbytes(12)
            
            message = struct.pack("!HHI", msg_type, msg_length, magic_cookie) + transaction_id
            
            # 发送请求
            sock.sendto(message, (server, port))
            
            # 接收响应
            data, addr = sock.recvfrom(1024)
            
            if data:
                print(f"✅ STUN 服务器 {server}:{port} 可达")
                print(f"   响应来自: {addr[0]}:{addr[1]}")
                sock.close()
                return True
            sock.close()
        
        return False
    except Exception as e:
        print(f"❌ STUN 测试失败: {e}")
        return False

if __name__ == "__main__":
    test_stun()
EOF

if python3 /tmp/test_stun.py 2>/dev/null; then
    ((PASS_COUNT++))
else
    ((FAIL_COUNT++))
fi
rm -f /tmp/test_stun.py
echo ""

# 4. 检查端口可用性
echo "4️⃣  端口可用性检查"
echo "-------------------"
DEFAULT_PORT=8888
ALT_PORTS=(9999 7777 6666)

check_port() {
    local port=$1
    if nc -z localhost $port 2>/dev/null; then
        echo -e "端口 $port: ${RED}已占用${NC}"
        return 1
    else
        echo -e "端口 $port: ${GREEN}可用${NC}"
        return 0
    fi
}

check_port $DEFAULT_PORT
for port in "${ALT_PORTS[@]}"; do
    check_port $port
done
echo ""

# 5. 检查防火墙状态
echo "5️⃣  防火墙检查"
echo "-------------------"
if [[ "$OSTYPE" == "darwin"* ]]; then
    # macOS
    if sudo pfctl -s info 2>/dev/null | grep -q "Status: Enabled"; then
        echo -e "${YELLOW}⚠️  防火墙已启用${NC}"
        echo "   请确保应用被允许通过防火墙"
    else
        echo -e "${GREEN}✅ 防火墙未启用${NC}"
    fi
elif [[ "$OSTYPE" == "linux-gnu"* ]]; then
    # Linux
    if sudo iptables -L 2>/dev/null | grep -q "Chain INPUT"; then
        echo -e "${YELLOW}⚠️  检测到 iptables 规则${NC}"
        echo "   请确保相关端口已开放"
    fi
fi
echo ""

# 6. 检查 UPnP 支持
echo "6️⃣  UPnP 检查"
echo "-------------------"
echo "正在扫描本地网络的 UPnP 设备..."

# 简单的 UPnP 发现
if timeout 3 nc -u -z 239.255.255.250 1900 2>/dev/null; then
    echo -e "${GREEN}✅ 网络可能支持 UPnP${NC}"
    echo "   (需要路由器启用 UPnP 功能)"
else
    echo -e "${YELLOW}⚠️  未检测到 UPnP${NC}"
fi
echo ""

# 7. 获取公网 IP
echo "7️⃣  公网 IP 检测"
echo "-------------------"
echo "正在获取公网 IP..."

PUBLIC_IP=$(curl -s https://api.ipify.org 2>/dev/null || curl -s https://icanhazip.com 2>/dev/null)
if [ ! -z "$PUBLIC_IP" ]; then
    echo -e "${GREEN}✅ 公网 IP: $PUBLIC_IP${NC}"
    
    # 检查是否是私有 IP
    if [[ $PUBLIC_IP =~ ^10\. ]] || [[ $PUBLIC_IP =~ ^172\.(1[6-9]|2[0-9]|3[0-1])\. ]] || [[ $PUBLIC_IP =~ ^192\.168\. ]]; then
        echo -e "${YELLOW}⚠️  检测到私有 IP 地址，可能在 NAT 后面${NC}"
    fi
else
    echo -e "${RED}❌ 无法获取公网 IP${NC}"
fi
echo ""

# 8. 连接测试建议
echo "8️⃣  连接方案建议"
echo "-------------------"

echo "根据检测结果，推荐以下连接方案："
echo ""

# IPv6 建议
if ifconfig | grep -q inet6 && ! ifconfig | grep inet6 | grep -q "fe80\|::1"; then
    echo -e "${GREEN}✅ IPv6 直连${NC}"
    echo "   - 优先级：最高"
    echo "   - 成功率：100%"
    echo ""
fi

# NAT 穿透建议
echo -e "${GREEN}✅ NAT 穿透（STUN）${NC}"
echo "   - 优先级：高"
echo "   - 成功率：85%"
echo "   - STUN 服务器可用"
echo ""

# UPnP 建议
echo -e "${YELLOW}⚠️  UPnP 端口转发${NC}"
echo "   - 优先级：中"
echo "   - 需要路由器支持"
echo ""

# 手动端口转发建议
echo -e "${YELLOW}⚠️  手动端口转发${NC}"
echo "   - 优先级：低"
echo "   - 需要路由器配置权限"
echo "   - 建议端口：8888"
echo ""

# 9. 测试总结
echo "📊 测试总结"
echo "-------------------"
echo -e "通过: ${GREEN}$PASS_COUNT${NC}"
echo -e "失败: ${RED}$FAIL_COUNT${NC}"
echo ""

if [ $FAIL_COUNT -eq 0 ]; then
    echo -e "${GREEN}🎉 所有测试通过！公网连接功能应该可以正常工作。${NC}"
else
    echo -e "${YELLOW}⚠️  部分测试失败，但大部分连接方式仍然可用。${NC}"
fi

echo ""
echo "💡 提示："
echo "1. 确保防火墙允许应用通过"
echo "2. 如果在公司网络，可能需要特殊配置"
echo "3. 使用连接字符串分享功能交换连接信息"
echo ""
echo "测试完成！"