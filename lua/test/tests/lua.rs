//! The behaviour lua.wasm must have on every runtime: errors and yields caught, Lua's own error before the
//! runtime's frame limit, and fixed number formatting, maths and table order.

use btm_lua_test::*;

/// Big enough that Lua's stack limit (LUAI_MAXSTACK, 1,000,000 slots) comes before the arena's.
const ARENA: usize = 128 << 20;

const SCRIPT: &str = r#"
function PcallError()
  local ok, e = pcall(error, 'boom', 0)
  local ok2, e2 = pcall(error, {code = 7})
  return tostring(ok) .. ' ' .. e .. ' ' .. tostring(ok2) .. ' ' .. e2.code
end

function YieldInPcall()
  local gen = coroutine.wrap(function()
    for i = 1, 3 do pcall(function() coroutine.yield(i) end) end
    return 'done'
  end)
  return table.concat({gen(), gen(), gen(), gen()}, ',')
end

function Coroutines()
  local co = coroutine.wrap(function(a) local s = a for i = 1, 3 do s = s + coroutine.yield(s) end return s end)
  return table.concat({co(1), co(2), co(3), co(4)}, ',')
end

function CStack()
  local depth, msg = 0, nil
  local function crec(n)
    depth = n
    local ok, e = pcall(crec, n + 1)
    if not ok and not msg then msg = e end
  end
  crec(1)
  return msg .. ' at depth ' .. depth
end

function LuaStack()
  local function rec(n) return rec(n + 1) + 1 end
  local ok, e = pcall(rec, 1)
  return tostring(ok) .. ' ' .. e
end

function Formats()
  return string.format('%.17g', 0.1) .. ' ' .. tostring(0.1) .. ' ' .. string.format('%.17g', math.sin(1))
    .. ' ' .. tostring(math.sin(1)) .. ' ' .. string.format('%.17g', 1 / 3) .. ' ' .. tostring(tonumber('0x1p-1074'))
    .. ' ' .. string.format('%.17g|%.17g|%.17g', math.exp(1.5), math.log(10), 1.1 ^ 7.3)
    .. ' ' .. tostring(2^63) .. ' ' .. tostring(-0.0) .. ' ' .. tostring(1e300 * 1e10) .. ' ' .. string.format('%a', 1.5)
    .. ' ' .. tostring(tonumber('  12.5e3  ')) .. ' ' .. tostring(math.tointeger(3.0))
end

function PairsOrder()
  local t, order = {}, {}
  for i = 1, 20 do t['key' .. i] = i end
  for k in pairs(t) do order[#order + 1] = k end
  return table.concat(order, ',')
end

function RandomSeed()
  local out = {}
  for _ = 1, 2 do
    math.randomseed()
    out[#out + 1] = math.random(1000000) .. ',' .. math.random(1000000) .. ',' .. math.random(1000000)
  end
  math.randomseed(0)
  out[#out + 1] = math.random(1000000)
  return table.concat(out, ' ')
end

function Sum(a, b, c) return a + b + c end

function Libraries()
  return table.concat({type(print), type(dofile), type(loadfile), type(io), type(os), type(package), type(debug),
    type(require), type(string), type(table), type(math), type(coroutine), type(utf8)}, ',')
end

function BinaryChunk()
  local ok, e = load(string.dump(function() return 1 end))
  return tostring(ok) .. ' ' .. e
end

function TextChunk()
  return load('return 6 * 7', 'c', 'b')()
end

function Garbage()
  collectgarbage() collectgarbage()
  local before = collectgarbage('count')
  local big = {} for i = 1, 100000 do big[i] = {i} end
  big = nil
  collectgarbage() collectgarbage()
  return collectgarbage('count') < before + 100 and 1 or 0
end

-- An error thrown through 90 nested C calls, all unwound to the one pcall.
function DeepError()
  local function f(n)
    if n == 0 then error('deep', 0) end
    return (string.gsub('a', 'a', function() return f(n - 1) end))
  end
  local ok, e = pcall(f, 90)
  return tostring(ok) .. ' ' .. e
end

function Spin() while true do end end
"#;

fn check<R: Runtime>(mut lua: Lua<R>) {
    assert_eq!(lua.new_state(ARENA), LUA_OK);
    assert_eq!(lua.load(SCRIPT).unwrap(), LUA_OK, "{}", lua.text());

    assert_eq!(lua.call("Sum", &[40, 1, 1]).unwrap(), (LUA_OK, 42));
    assert_eq!(
        lua.call("Sum", &[i64::MAX, 1, 0]).unwrap(),
        (LUA_OK, i64::MIN)
    );
    assert_eq!(
        lua.text_of("RandomSeed"),
        "275394,909833,391084 275394,909833,391084 275394"
    );
    assert_eq!(lua.text_of("PcallError"), "false boom false 7");
    assert_eq!(lua.text_of("YieldInPcall"), "1,2,3,done");
    assert_eq!(lua.text_of("Coroutines"), "1,3,6,10");
    assert_eq!(lua.text_of("CStack"), "C stack overflow at depth 98");
    assert_eq!(lua.text_of("LuaStack"), "false chunk:33: stack overflow");
    assert_eq!(lua.text_of("DeepError"), "false deep");
    assert_eq!(
        lua.text_of("Formats"),
        "0.10000000000000001 0.1 0.8414709848078965 0.8414709848079 0.33333333333333331 4.9406564584125e-324 \
         4.4816890703380645|2.3025850929940459|2.0052411193823754 9.2233720368548e+18 -0.0 inf 0x1.8p+0 12500.0 3"
    );
    assert_eq!(lua.text_of("PairsOrder"), "key2,key6,key3,key12,key11,key9,key16,key13,key20,key8,key19,key10,key5,key18,key17,key4,key1,key14,key7,key15");
    assert_eq!(
        lua.text_of("Libraries"),
        "nil,nil,nil,nil,nil,nil,nil,nil,table,table,table,table,table"
    );
    assert_eq!(
        lua.text_of("BinaryChunk"),
        "nil attempt to load a binary chunk (mode is 't')"
    );
    assert_eq!(lua.call("TextChunk", &[]).unwrap(), (LUA_OK, 42));
    assert_eq!(lua.call("Garbage", &[]).unwrap(), (LUA_OK, 1));

    let (st, _) = lua.call("Missing", &[]).unwrap();
    assert_eq!(st, LUA_ERRRUN);
    assert_eq!(lua.load("error('x', 0)").unwrap(), LUA_ERRRUN);
    assert_eq!(lua.text(), "x");
    assert_eq!(lua.load("this is not lua").unwrap(), LUA_ERRSYNTAX);
    assert_eq!(lua.text(), "chunk:1: syntax error near 'is'");

    // Fuel is the backstop: running out traps the module. After btm_lua_recover, a new state works.
    lua.rt.set_fuel(1_000_000);
    assert!(lua.call("Spin", &[]).is_err());
    lua.rt.set_fuel(i64::MAX);
    lua.rt.call("btm_lua_recover", &[]).unwrap();
    assert_eq!(lua.new_state(1 << 20), LUA_OK);
    assert_eq!(lua.load(SCRIPT).unwrap(), LUA_OK);
    assert_eq!(lua.text_of("DeepError"), "false deep");
    assert_eq!(lua.call("Sum", &[1, 2, 3]).unwrap(), (LUA_OK, 6));
}

fn memory_limit<R: Runtime>(mut lua: Lua<R>) {
    assert_eq!(lua.new_state(1 << 20), LUA_OK);
    let chunk = "local t = {} local ok, e = pcall(function() while true do t[#t + 1] = string.rep('x', 1000) .. #t end end) \
                 t = nil collectgarbage() return e .. ' ' .. tostring(collectgarbage('count') < 512)";
    assert_eq!(lua.load(chunk).unwrap(), LUA_OK);
    assert_eq!(lua.text(), "not enough memory true");
    assert_eq!(lua.load("return #string.rep('y', 100000)").unwrap(), LUA_OK);
    assert_eq!(lua.text(), "100000");
}

#[test]
fn wasmi() {
    check(interp::lua(ARENA));
}

#[test]
fn wasmi_memory_limit() {
    memory_limit(interp::lua(1 << 20));
}

#[cfg(feature = "jit")]
#[test]
fn wasmtime() {
    check(jit::lua(ARENA));
}

#[cfg(feature = "jit")]
#[test]
fn wasmtime_memory_limit() {
    memory_limit(jit::lua(1 << 20));
}
