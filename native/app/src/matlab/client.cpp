// Private Windows child. Each process loads exactly one MATLAB installation.
#define NOMINMAX
#include <windows.h>
#include <MatlabEngine.hpp>
#include <algorithm>
#include <chrono>
#include <filesystem>
#include <iostream>
#include <mutex>
#include <sstream>
#include <thread>

namespace me = matlab::engine;
namespace fs = std::filesystem;
using namespace std::chrono_literals;
using Text = std::u16string;
using Engine = std::unique_ptr<me::MATLABEngine>;

static std::string utf8(const Text& s) {
    return me::convertUTF16StringToUTF8String(s);
}
static Text text(const std::string& s) {
    return me::convertUTF8StringToUTF16String(s);
}
static std::string quote(const std::string& s) {
    std::string out = "\"";
    for (unsigned char c : s) {
        if (c == '"' || c == '\\') out += '\\';
        if (c < 32) {
            const char* digits = "0123456789abcdef";
            out += "\\u00";
            out += digits[c >> 4];
            out += digits[c & 15];
        } else out += c;
    }
    return out + '"';
}
static std::mutex output;
static void send(const std::string& key, const std::string& json) {
    std::lock_guard<std::mutex> lock(output);
    std::cout << "{\"" << key << "\":" << json << "}" << std::endl;
}
struct Log : me::StreamBuffer {
    std::streamsize xsputn(const char16_t* s, std::streamsize n) override {
        send("log",quote(utf8(Text(s,n))));
        return n;
    }
    int_type overflow(int_type ch) override {
        if (!traits_type::eq_int_type(ch,traits_type::eof())) {
            char16_t c = traits_type::to_char_type(ch);
            xsputn(&c,1);
        }
        return traits_type::not_eof(ch);
    }
};
static bool cancelled() { return fs::exists(L"cancel"); }

template<class T>
T wait(me::FutureResult<T> f, bool probe = false) {
    const auto end = std::chrono::steady_clock::now() + 6s;
    while (f.wait_for(80ms) == std::future_status::timeout) {
        if (cancelled() || (probe && std::chrono::steady_clock::now() >= end)) {
            f.cancel();
            throw std::runtime_error("MATLAB operation interrupted or timed out");
        }
    }
    return f.get();
}
static Text literal(Text s) {
    for (size_t i = 0; (i = s.find(u'\'', i)) != Text::npos; i += 2)
        s.insert(i,1,u'\'');
    return u"'" + s + u"'";
}
static bool matches(Engine& client,const fs::path& root) {
    matlab::data::CharArray actual = wait(client->fevalAsync(u"matlabroot",std::vector<matlab::data::Array>{}),true);
    return fs::equivalent(root,fs::path(actual.toUTF16()));
}
static std::string evalString(Engine& client, const Text& expression) {
    matlab::data::ArrayFactory factory;
    std::vector<matlab::data::Array> args{factory.createCharArray(expression)};
    matlab::data::CharArray result = wait(client->fevalAsync(u"eval",args));
    return utf8(result.toUTF16());
}
static Text desktop(const fs::path& root) {
    const auto id = "PIL_" + std::to_string(GetCurrentProcessId()) + "_" + std::to_string(GetTickCount64());
    auto exe = root / L"bin/matlab.exe";
    auto args = L"\"" + exe.wstring() + L"\" -desktop -r \"matlab.engine.shareEngine('" +
        std::wstring(id.begin(),id.end()) + L"')\"";
    STARTUPINFOW si{sizeof(si)};
    PROCESS_INFORMATION pi{};
    if (!CreateProcessW(exe.c_str(),args.data(),nullptr,nullptr,FALSE,0,nullptr,root.c_str(),&si,&pi))
        throw std::runtime_error("Failed to launch MATLAB desktop");
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    while (!cancelled()) {
        auto names = me::findMATLAB();
        if (std::find(names.begin(),names.end(),text(id)) != names.end()) return text(id);
        std::this_thread::sleep_for(300ms);
    }
    throw std::runtime_error("MATLAB desktop startup interrupted");
}

class Session {
    fs::path root;
    Engine client;
    Text current;
    bool owned = false;

    bool alive() {
        if (!client) return false;
        try { if (matches(client,root)) return true; } catch (...) {}
        client.reset();
        return false;
    }
    Engine attach(const Text& name) {
        auto candidate = wait(me::connectMATLABAsync(name),true);
        if (!matches(candidate,root)) throw std::runtime_error("MATLAB installation mismatch");
        return candidate;
    }
    std::string list() {
        std::string names;
        if (alive()) names = quote(utf8(current));
        for (auto& name : me::findMATLAB()) {
            if (cancelled()) break;
            if (client && name == current) continue;
            try {
                auto candidate = attach(name);
                if (!names.empty()) names += ',';
                names += quote(utf8(name));
            } catch (const std::exception& e) {send("log",quote(e.what()));}
        }
        return "{\"names\":[" + names + "]}";
    }
    void connect(const Text& preferred,bool exact,bool show) {
        if (alive() && (preferred.empty() || preferred == current)) return;
        auto names = me::findMATLAB();
        auto it = std::find(names.begin(),names.end(),preferred);
        if (it != names.end()) std::iter_swap(it,names.begin());
        for (const auto& name : names) {
            if (cancelled()) throw std::runtime_error("Cancelled");
            if (exact && name != preferred) continue;
            try {
                client = attach(name);
                current = name;
                owned = false;
                return;
            } catch (const std::exception& e) {
                if (exact) throw;
                send("log",quote(e.what()));
            }
        }
        if (exact) throw std::runtime_error("Selected session is no longer available");
        if (cancelled()) throw std::runtime_error("Cancelled");
        if (show) {
            current = desktop(root);
            client = attach(current);
        } else {
            current = u"PIL (background)";
            client = wait(me::startMATLABAsync({u"-nodesktop",u"-nosplash"}));
        }
        owned = !show;
        if (!alive()) throw std::runtime_error("Unexpected MATLAB installation");
    }
public:
    explicit Session(fs::path dir):root(std::move(dir)) {}
    std::string handle(const std::vector<Text>& args) {
        const auto& op = args.at(0);
        if (op == u"list") return list();
        if (op == u"connect") {
            connect(args.at(1),args.at(2)==u"1",args.at(3)==u"1");
            auto info = evalString(client,
                u"jsonencode(struct('version',version,'ext',mexext,'compiler',"
                u"strjoin(arrayfun(@(c)strjoin({c.Name,c.Version,c.Location,c.MexOpt},' | '),"
                u"mex.getCompilerConfigurations('C','Selected'),'UniformOutput',false),',')))");
            if (info.empty() || info.back()!='}') throw std::runtime_error("Invalid MATLAB response");
            info.pop_back();
            return info + ",\"name\":" + quote(utf8(current)) + ",\"owned\":" + (owned?"true}":"false}");
        }
        if (!client) throw std::runtime_error("MATLAB is disconnected");
        auto log = std::make_shared<Log>();
        if (op == u"build") wait(client->evalAsync(u"run(" + literal(args.at(1)) + u");",log,log));
        else if (op == u"path") wait(client->evalAsync(u"addpath(" + literal(args.at(1)) + u");",log,log));
        else throw std::runtime_error("Unknown MATLAB request");
        return "{}";
    }
};

int wmain(int argc,wchar_t** argv) {
    if (argc != 2) return 1;
    {
        Session session{fs::path(argv[1])};
        std::string line;
        while (std::getline(std::cin,line)) {
            try {
                std::vector<Text> args;
                std::istringstream fields(line);
                std::string field;
                while (std::getline(fields,field,'\t')) args.push_back(text(field));
                send("ok",session.handle(args));
            } catch (const std::exception& e) {send("error",quote(e.what()));}
        }
    }
    me::terminateEngineClient();
}
