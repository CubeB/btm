//! The language as section 5 of specs/lua.md fixes it, on every runtime: errors and yields caught, Lua's own errors
//! before the runtime's frame limit, the libraries, and fixed number formatting, maths and table order.

mod common;
use common::*;

fn mods() -> Vec<ModSpec> {
    vec![ModSpec::new("a", 64 * MIB).store(65536)]
}

fn language<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    fn check<R: Runtime>(t: &mut T<R>, body: &str, want: &str) {
        let got = t.probe(0, body);
        assert_eq!(got, want, "{body}");
    }
    check(&mut t, "local ok, e = pcall(error, 'boom', 0) local ok2, e2 = pcall(error, {code = 7}) return ok, e, ok2, e2.code",
       "false boom false 7");
    check(&mut t, "local gen = coroutine.wrap(function() for i = 1, 3 do pcall(function() coroutine.yield(i) end) end return 'done' end)
        return gen(), gen(), gen(), gen()", "1 2 3 done");
    check(&mut t, "local co = coroutine.wrap(function(a) local s = a for i = 1, 3 do s = s + coroutine.yield(s) end return s end)
        return co(1), co(2), co(3), co(4)", "1 3 6 10");
    check(&mut t, "local depth, msg = 0, nil
        local function crec(n) depth = n local ok, e = pcall(crec, n + 1) if not ok and not msg then msg = e end end
        crec(1) return msg, depth", "C stack overflow 97");
    // Wide frames, so that Lua's stack reaches its 1,000,000 slots before the arena's end.
    let s = t.probe(0, "local a = {} for i = 1, 200 do a[i] = i end local function rec(...) return rec(...) + 1 end return pcall(rec, table.unpack(a))");
    assert!(
        s.starts_with("false s") && s.ends_with(": stack overflow"),
        "{s}"
    );
    check(&mut t, "local function f(n) if n == 0 then error('deep', 0) end return (string.gsub('a', 'a', function() return f(n - 1) end)) end
        return pcall(f, 90)", "false deep");
    check(&mut t, "return string.format('%.17g', 0.1), tostring(0.1), string.format('%.17g', math.sin(1)), tostring(math.sin(1)),
        string.format('%.17g', 1 / 3), tostring(tonumber('0x1p-1074')),
        string.format('%.17g|%.17g|%.17g', math.exp(1.5), math.log(10), 1.1 ^ 7.3), tostring(-0.0), tostring(1e300 * 1e10),
        string.format('%a', 1.5), tostring(tonumber('  12.5e3  ')), tostring(math.tointeger(3.0))",
       "0.10000000000000001 0.1 0.8414709848078965 0.8414709848079 0.33333333333333331 4.9406564584125e-324 \
        4.4816890703380645|2.3025850929940459|2.0052411193823754 -0.0 inf 0x1.8p+0 12500.0 3");
    // Section 7, examples 3 to 5, and the NaNs of section 5.
    check(&mut t, "local t, o = {}, {} t.alpha = true t.beta = true t.gamma = true t.delta = true for k in pairs(t) do o[#o + 1] = k end
        return table.concat(o, ',')", "beta,delta,gamma,alpha");
    check(&mut t, "return tostring(2^63), tostring(1e100), tostring(3/2), tostring(10//3), tostring(1/3), string.format('%a', 1.0)",
       "9.2233720368548e+18 1e+100 1.5 3 0.33333333333333 0x1p+0");
    check(
        &mut t,
        "return load(string.dump(function() end), 'x', 'b')",
        "nil attempt to load a binary chunk (mode is 't')",
    );
    check(&mut t, "return tostring(0/0), tostring(-(0/0)), (string.pack('<d', 0/0):gsub('.', function(c) return string.format('%02x', c:byte()) end))",
       "nan -nan 000000000000f87f");
    check(&mut t, "local t, o = {}, {} for i = 1, 20 do t['key' .. i] = i end for k in pairs(t) do o[#o + 1] = k end return table.concat(o, ',')",
       "key2,key6,key3,key12,key11,key9,key16,key13,key20,key8,key19,key10,key5,key18,key17,key4,key1,key14,key7,key15");
    check(
        &mut t,
        "local t = {} for i = 1, 8 do t[i] = (9 - i) % 5 end local n = 0
        table.sort(t, function(a, b) n = n + 1 return a < b end) return table.concat(t, ','), n",
        "0,1,1,2,2,3,3,4 19",
    );
    check(
        &mut t,
        "return ('A\\xe9b'):upper(), ('\\xe9'):find('%a'), _VERSION",
        "A\u{fffd}B nil Lua 5.4",
    );
    check(&mut t, "return type(print), type(dofile), type(loadfile), type(warn), type(io), type(os), type(package), type(debug), type(require),
        type(string), type(table), type(math), type(coroutine), type(utf8), type(load), type(collectgarbage)",
       "nil nil nil nil nil nil nil nil nil table table table table table function function");
    check(
        &mut t,
        "return math.pow, math.ldexp, math.log10",
        "nil nil nil",
    );
    check(&mut t, "return load('return 6 * 7', 'c', 'b')()", "42");
    check(&mut t, "collectgarbage() collectgarbage() local before = collectgarbage('count')
        local big = {} for i = 1, 100000 do big[i] = {i} end big = nil collectgarbage() collectgarbage()
        return collectgarbage('count') < before + 100", "true");
}
both!(language_all, mods(), language);
