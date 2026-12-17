"""
Headless MetaTrader 5 IPC worker for Advanced Meta UI.
Communicates with the Rust backend over stdin/stdout newline-delimited JSON.
Requires zero MQL5 code, zero Expert Advisors, and zero chart attachments.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timedelta, timezone
import glob
import json
import os
import queue
import sys
import threading
import time
from typing import Any
import urllib.request
import xml.etree.ElementTree as ET

import MetaTrader5 as mt5

MAGIC_NUMBER = 20261203
SLIPPAGE_POINTS = 20
TICK_POLL_SEC = 0.08
STATE_POLL_SEC = 0.18
FAST_POST_TRADE_POLL_SEC = 0.08
RECONNECT_SEC = 3.0

TIMEFRAME_MAP = {
    "M1": mt5.TIMEFRAME_M1,
    "M2": mt5.TIMEFRAME_M2,
    "M3": mt5.TIMEFRAME_M3,
    "M5": mt5.TIMEFRAME_M5,
    "M10": mt5.TIMEFRAME_M10,
    "M4": mt5.TIMEFRAME_M4,
    "M6": mt5.TIMEFRAME_M6,
    "M12": mt5.TIMEFRAME_M12,
    "M20": mt5.TIMEFRAME_M20,
    "H3": mt5.TIMEFRAME_H3,
    "M15": mt5.TIMEFRAME_M15,
    "M30": mt5.TIMEFRAME_M30,
    "H1": mt5.TIMEFRAME_H1,
    "H2": mt5.TIMEFRAME_H2,
    "H4": mt5.TIMEFRAME_H4,
    "H6": mt5.TIMEFRAME_H6,
    "H8": mt5.TIMEFRAME_H8,
    "H12": mt5.TIMEFRAME_H12,
    "D1": mt5.TIMEFRAME_D1,
    "W1": mt5.TIMEFRAME_W1,
    "MN1": mt5.TIMEFRAME_MN1,
}

ORDER_TYPE_NAMES = {
    mt5.ORDER_TYPE_BUY: "BUY",
    mt5.ORDER_TYPE_SELL: "SELL",
    mt5.ORDER_TYPE_BUY_LIMIT: "BUY_LIMIT",
    mt5.ORDER_TYPE_SELL_LIMIT: "SELL_LIMIT",
    mt5.ORDER_TYPE_BUY_STOP: "BUY_STOP",
    mt5.ORDER_TYPE_SELL_STOP: "SELL_STOP",
    mt5.ORDER_TYPE_BUY_STOP_LIMIT: "BUY_STOP_LIMIT",
    mt5.ORDER_TYPE_SELL_STOP_LIMIT: "SELL_STOP_LIMIT",
}

TRADE_MODE_NAMES = {
    mt5.ACCOUNT_TRADE_MODE_DEMO: "DEMO",
    mt5.ACCOUNT_TRADE_MODE_CONTEST: "CONTEST",
    mt5.ACCOUNT_TRADE_MODE_REAL: "REAL",
}

SUCCESS_RETCODES = {
    mt5.TRADE_RETCODE_DONE,
    mt5.TRADE_RETCODE_PLACED,
    mt5.TRADE_RETCODE_DONE_PARTIAL,
}

DEAL_TYPE_NAMES = {
    mt5.DEAL_TYPE_BUY: "BUY",
    mt5.DEAL_TYPE_SELL: "SELL",
    mt5.DEAL_TYPE_BALANCE: "BALANCE",
    mt5.DEAL_TYPE_CREDIT: "CREDIT",
    mt5.DEAL_TYPE_CHARGE: "CHARGE",
    mt5.DEAL_TYPE_CORRECTION: "CORRECTION",
    mt5.DEAL_TYPE_BONUS: "BONUS",
    mt5.DEAL_TYPE_COMMISSION: "COMMISSION",
    mt5.DEAL_TYPE_INTEREST: "INTEREST",
}

DEAL_ENTRY_NAMES = {
    mt5.DEAL_ENTRY_IN: "IN",
    mt5.DEAL_ENTRY_OUT: "OUT",
    mt5.DEAL_ENTRY_INOUT: "IN/OUT",
    mt5.DEAL_ENTRY_OUT_BY: "OUT_BY",
}

ORDER_STATE_NAMES = {
    mt5.ORDER_STATE_STARTED: "STARTED",
    mt5.ORDER_STATE_PLACED: "PLACED",
    mt5.ORDER_STATE_CANCELED: "CANCELED",
    mt5.ORDER_STATE_PARTIAL: "PARTIAL",
    mt5.ORDER_STATE_FILLED: "FILLED",
    mt5.ORDER_STATE_REJECTED: "REJECTED",
    mt5.ORDER_STATE_EXPIRED: "EXPIRED",
}

_write_lock = threading.Lock()
_last_emitted: dict[str, str] = {}
_agg_cursors: dict[tuple[str, str], dict[int, int]] = {}
_symbol_aliases: dict[str, str] = {}


def emit(payload: dict[str, Any]) -> None:
    line = json.dumps(payload, separators=(",", ":"))
    with _write_lock:
        sys.stdout.write(line + "\n")
        sys.stdout.flush()


def emit_if_changed(key: str, payload: dict[str, Any], force: bool = False) -> bool:
    line = json.dumps(payload, separators=(",", ":"))
    if not force and _last_emitted.get(key) == line:
        return False
    _last_emitted[key] = line
    with _write_lock:
        sys.stdout.write(line + "\n")
        sys.stdout.flush()
    return True


def emit_error(message: str, request_id: str = "") -> None:
    emit({"type": "error", "request_id": request_id, "message": message})


def stdin_reader(cmd_queue: queue.Queue[dict[str, Any] | None]) -> None:
    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        try:
            cmd = json.loads(line)
            if isinstance(cmd, dict):
                cmd_queue.put(cmd)
        except json.JSONDecodeError as exc:
            emit_error(f"Invalid command JSON: {exc}")
    cmd_queue.put(None)


def infer_filling_mode(symbol: str) -> int:
    info = mt5.symbol_info(symbol)
    if info is None:
        return mt5.ORDER_FILLING_IOC
    filling = getattr(info, "filling_mode", 0)
    if filling & 1:
        return mt5.ORDER_FILLING_FOK
    if filling & 2:
        return mt5.ORDER_FILLING_IOC
    return mt5.ORDER_FILLING_RETURN


def send_hello() -> bool:
    acct = mt5.account_info()
    if acct is None:
        return False

    term = mt5.terminal_info()
    all_syms = mt5.symbols_get() or ()
    visible = [s.name for s in all_syms if getattr(s, "visible", False)]
    if not visible:
        visible = [s.name for s in all_syms]

    emit(
        {
            "type": "hello",
            "account": int(acct.login),
            "broker": str(acct.company or ""),
            "server": str(acct.server or ""),
            "currency": str(acct.currency or "USD"),
            "leverage": int(acct.leverage or 0),
            "trade_mode": TRADE_MODE_NAMES.get(acct.trade_mode, "DEMO"),
            "terminal_path": str(getattr(term, "path", "") or ""),
            "symbols": visible[:250],
        }
    )
    return True


def send_account(force: bool = False) -> bool:
    acct = mt5.account_info()
    if acct is None:
        return False
    emit_if_changed(
        "account",
        {
            "type": "account",
            "balance": round(float(acct.balance), 2),
            "equity": round(float(acct.equity), 2),
            "margin": round(float(acct.margin), 2),
            "free_margin": round(float(acct.margin_free), 2),
            "profit": round(float(acct.profit), 2),
            "currency": str(acct.currency or "USD"),
        },
        force=force,
    )
    return True


_symbol_tick_specs: dict[str, tuple[float, float]] = {}


def _get_tick_spec(symbol: str) -> tuple[float, float]:
    cached = _symbol_tick_specs.get(symbol)
    if cached is not None:
        return cached
    info = mt5.symbol_info(symbol)
    if info is not None:
        tv = float(getattr(info, "trade_tick_value", 0.0) or 0.0)
        ts = float(getattr(info, "trade_tick_size", 0.0) or getattr(info, "point", 0.0) or 0.0)
        if tv > 0 and ts > 0:
            _symbol_tick_specs[symbol] = (tv, ts)
            return tv, ts
    return 0.0, 0.0


def send_positions(force: bool = False) -> None:
    positions = mt5.positions_get()
    if positions is None:
        positions = ()
    items = []
    for p in positions:
        side = "BUY" if p.type == mt5.POSITION_TYPE_BUY else "SELL"
        tv, ts = _get_tick_spec(str(p.symbol))
        items.append(
            {
                "ticket": int(p.ticket),
                "symbol": str(p.symbol),
                "side": side,
                "volume": float(p.volume),
                "open_price": float(p.price_open),
                "current_price": float(p.price_current),
                "sl": float(p.sl),
                "tp": float(p.tp),
                "profit": round(float(p.profit), 2),
                "swap": round(float(p.swap), 2),
                "open_time": int(p.time),
                "comment": str(p.comment or ""),
                "tick_value": tv,
                "tick_size": ts,
            }
        )
    emit_if_changed("positions", {"type": "positions", "items": items}, force=force)


def send_orders(force: bool = False) -> None:
    orders = mt5.orders_get()
    if orders is None:
        orders = ()
    items = []
    for o in orders:
        tv, ts = _get_tick_spec(str(o.symbol))
        items.append(
            {
                "ticket": int(o.ticket),
                "symbol": str(o.symbol),
                "order_type": ORDER_TYPE_NAMES.get(o.type, str(o.type)),
                "volume": float(o.volume_current),
                "price": float(o.price_open),
                "sl": float(o.sl),
                "tp": float(o.tp),
                "time_setup": int(o.time_setup),
                "comment": str(o.comment or ""),
                "tick_value": tv,
                "tick_size": ts,
            }
        )
    emit_if_changed("orders", {"type": "orders", "items": items}, force=force)


def _usd_rate_for_asset(asset: str, acct_currency: str) -> float:
    if asset == acct_currency:
        return 1.0
    direct = f"{asset}{acct_currency}"
    t = mt5.symbol_info_tick(direct)
    if t is not None and t.bid > 0:
        return float((t.bid + t.ask) / 2.0)
    inverse = f"{acct_currency}{asset}"
    t2 = mt5.symbol_info_tick(inverse)
    if t2 is not None and t2.bid > 0:
        return 1.0 / float((t2.bid + t2.ask) / 2.0)
    return 0.0


def send_exposure(force: bool = False) -> None:
    acct = mt5.account_info()
    if acct is None:
        return
    acct_curr = str(acct.currency or "USD")
    positions = mt5.positions_get() or ()

    net_volumes: dict[str, float] = {acct_curr: float(acct.equity)}
    acct_values: dict[str, float] = {acct_curr: float(acct.equity)}
    rates: dict[str, float] = {acct_curr: 1.0}

    for p in positions:
        sym = str(p.symbol)
        si = mt5.symbol_info(sym)
        if si is None:
            continue
        contract = float(si.trade_contract_size or 100000.0)
        units = float(p.volume) * contract
        sign = 1.0 if p.type == mt5.POSITION_TYPE_BUY else -1.0
        base = str(si.currency_base or "")
        quote = str(si.currency_profit or "")

        # Metals / CFDs where currency_base == currency_profit (e.g. XAUUSD reports USD/USD)
        if not base or base == quote:
            base = sym[:3] if len(sym) >= 6 else sym

        base_delta = sign * units
        net_volumes[base] = net_volumes.get(base, 0.0) + base_delta

        cur_price = float(p.price_current or p.price_open or 0.0)
        if quote:
            quote_delta = -sign * units * cur_price
            net_volumes[quote] = net_volumes.get(quote, 0.0) + quote_delta

    for asset, vol in list(net_volumes.items()):
        if asset == acct_curr:
            rates[asset] = 1.0
            acct_values[asset] = vol
            continue
        rate = _usd_rate_for_asset(asset, acct_curr)
        if rate == 0.0:
            # Try symbol directly against account currency (e.g. XAUUSD)
            t = mt5.symbol_info_tick(f"{asset}{acct_curr}")
            if t is not None and t.bid > 0:
                rate = float((t.bid + t.ask) / 2.0)
        rates[asset] = rate
        acct_values[asset] = vol * rate if rate > 0 else 0.0

    total_abs = sum(abs(v) for v in acct_values.values()) or 1.0
    items = []
    for asset, vol in net_volumes.items():
        if abs(vol) < 1e-6 and asset != acct_curr:
            continue
        val = acct_values.get(asset, 0.0)
        items.append(
            {
                "asset": asset,
                "volume": round(vol, 2),
                "rate": round(rates.get(asset, 0.0), 5),
                "account_value": round(val, 2),
                "pct": round((abs(val) / total_abs) * 100.0, 2),
            }
        )
    items.sort(key=lambda x: abs(x["account_value"]), reverse=True)
    emit_if_changed("exposure", {"type": "exposure", "items": items}, force=force)


def send_tick(symbol: str, tick: Any) -> None:
    emit(
        {
            "type": "tick",
            "symbol": symbol,
            "bid": float(tick.bid),
            "ask": float(tick.ask),
            "last": float(tick.last),
            "volume": int(tick.volume),
            "time_msc": int(tick.time_msc),
        }
    )


def _serialize_rates(rates: Any, digits: int) -> list[dict[str, Any]]:
    return [
        {
            "time": int(r["time"]),
            "open": round(float(r["open"]), digits),
            "high": round(float(r["high"]), digits),
            "low": round(float(r["low"]), digits),
            "close": round(float(r["close"]), digits),
            "volume": int(r["tick_volume"]),
        }
        for r in rates
    ]


_UNIT_SECONDS = {"M": 60, "H": 3600, "D": 86400, "W": 604800, "MN": 2592000}
# Native intraday/daily labels usable as a source, largest first.
_SOURCES = (
    ("D1", 86400), ("H12", 43200), ("H8", 28800), ("H6", 21600), ("H4", 14400),
    ("H3", 10800), ("H2", 7200), ("H1", 3600), ("M30", 1800), ("M20", 1200),
    ("M15", 900), ("M12", 720), ("M10", 600), ("M6", 360), ("M5", 300),
    ("M4", 240), ("M3", 180), ("M2", 120), ("M1", 60),
)


def _aggregation_plan(tf_str: str) -> tuple[str, int, str, int] | None:
    """(source label, source bars per candle, unit, count) for non-native timeframes."""
    if tf_str in TIMEFRAME_MAP:
        return None
    unit = tf_str.rstrip("0123456789")
    digits = tf_str[len(unit):]
    if unit not in _UNIT_SECONDS or not digits or int(digits) <= 0:
        return None
    n = int(digits)
    if unit in ("D", "W", "MN"):
        return {"D": "D1", "W": "W1", "MN": "MN1"}[unit], n, unit, n
    secs = n * _UNIT_SECONDS[unit]
    for label, src_secs in _SOURCES:
        if secs % src_secs == 0:
            return label, secs // src_secs, unit, n
    return None


def _agg_bucket(t: int, unit: str, n: int) -> int:
    if unit == "MN":
        d = datetime.fromtimestamp(t, timezone.utc)
        year, month0 = divmod((d.year * 12 + d.month - 1) // n * n, 12)
        return int(datetime(year, month0 + 1, 1, tzinfo=timezone.utc).timestamp())
    size = n * _UNIT_SECONDS[unit]
    if unit == "W":
        # MT5 stamps W1 bars on Sunday; buckets start Monday (epoch was a Thursday).
        return (t + 4 * 86400) // size * size - 3 * 86400
    return t // size * size


def _aggregate_bars(
    rates: Any,
    unit: str,
    n: int,
    digits: int,
    drop_oldest_incomplete: bool,
) -> tuple[list[dict[str, Any]], int]:
    """Aggregate ascending MT5 rates into OHLCV candles of `n` units."""
    buckets: list[dict[str, Any]] = []
    bucket_counts: list[int] = []

    for r in rates:
        t = int(r["time"])
        b_time = _agg_bucket(t, unit, n)
        o = round(float(r["open"]), digits)
        h = round(float(r["high"]), digits)
        l = round(float(r["low"]), digits)
        c = round(float(r["close"]), digits)
        v = int(r["tick_volume"])

        if not buckets or buckets[-1]["time"] != b_time:
            buckets.append(
                {"time": b_time, "open": o, "high": h, "low": l, "close": c, "volume": v}
            )
            bucket_counts.append(1)
        else:
            cur = buckets[-1]
            cur["high"] = max(cur["high"], h)
            cur["low"] = min(cur["low"], l)
            cur["close"] = c
            cur["volume"] += v
            bucket_counts[-1] += 1

    dropped = 0
    if drop_oldest_incomplete and len(buckets) > 1:
        dropped = bucket_counts[0]
        buckets = buckets[1:]

    return buckets, dropped


def _fetch_bars_for_timeframe(
    symbol: str,
    tf_str: str,
    start_pos: int,
    count: int,
    digits: int,
) -> tuple[list[dict[str, Any]] | None, bool]:
    plan = _aggregation_plan(tf_str)
    if plan is not None:
        source, factor, unit, n = plan
        cursors = _agg_cursors.setdefault((symbol, tf_str), {})
        held = max((k for k in cursors if k <= start_pos), default=None) if start_pos else None
        prev = None if held is None else cursors[held] + (start_pos - held) * factor
        overlap = max(30, min(1000, factor * 10))
        if start_pos == 0:
            src_start, extra = 0, factor * 2
        else:
            pos = prev if prev is not None else start_pos * factor
            src_start, extra = max(0, pos - overlap), overlap + factor
        src_count = min(15000, count * factor + extra)
        rates = mt5.copy_rates_from_pos(symbol, TIMEFRAME_MAP[source], src_start, src_count)
        if rates is None or len(rates) == 0:
            return None, False

        reached_end = len(rates) < src_count
        bars, dropped = _aggregate_bars(
            rates, unit, n, digits, drop_oldest_incomplete=(not reached_end)
        )
        if start_pos == 0 and len(bars) > count:
            bars = bars[-count:]
            oldest = bars[0]["time"]
            cursors[len(bars)] = sum(
                1 for r in rates if _agg_bucket(int(r["time"]), unit, n) >= oldest
            )
        else:
            # Drop candles the previous page already covered (same as the Rust worker).
            if prev is not None and prev > src_start:
                idx = len(rates) - (prev - src_start)
                if idx < 0:
                    bars = []
                else:
                    edge = _agg_bucket(int(rates[idx]["time"]), unit, n)
                    bars = [b for b in bars if b["time"] < edge]
            cursors[start_pos + len(bars)] = src_start + len(rates) - dropped
        return bars, (not reached_end)

    tf_const = TIMEFRAME_MAP.get(tf_str, mt5.TIMEFRAME_M15)
    rates = mt5.copy_rates_from_pos(symbol, tf_const, start_pos, count)
    if rates is None or len(rates) == 0:
        return None, False
    return _serialize_rates(rates, digits), len(rates) >= count


def _resolve_symbol(symbol: str) -> str:
    req = symbol.strip()
    if not req:
        return symbol
    cached = _symbol_aliases.get(req.lower())
    if cached:
        return cached
    if mt5.symbol_select(req, True) and mt5.symbol_info(req) is not None:
        _symbol_aliases[req.lower()] = req
        return req
    req_low = req.lower()
    all_syms = mt5.symbols_get() or ()
    for s in all_syms:
        if s.name.lower() == req_low and mt5.symbol_select(s.name, True):
            _symbol_aliases[req_low] = s.name
            return s.name
    for s in all_syms:
        if s.name.lower().startswith(req_low) and mt5.symbol_select(s.name, True):
            _symbol_aliases[req_low] = s.name
            return s.name
    return req


def handle_get_bars(cmd: dict[str, Any], attempt: int = 0) -> dict[str, Any] | None:
    req_id = str(cmd.get("request_id", ""))
    req_symbol = str(cmd.get("symbol", "EURUSD"))
    tf_str = str(cmd.get("timeframe", "M15"))
    count = max(10, min(5000, int(cmd.get("count", 500))))
    start_pos = max(0, int(cmd.get("start_pos", 0)))

    symbol = _resolve_symbol(req_symbol)
    selected = mt5.symbol_select(symbol, True)
    sym_info = mt5.symbol_info(symbol)
    if sym_info is None or not selected:
        err = mt5.last_error()
        emit_error(
            f"Symbol '{req_symbol}' is unavailable on this MT5 server ({err})",
            req_id,
        )
        return None
    digits = int(sym_info.digits)

    bars, has_more = _fetch_bars_for_timeframe(symbol, tf_str, start_pos, count, digits)
    if bars is None or len(bars) == 0:
        if attempt < 3:
            # MT5 often downloads .hcc history asynchronously on first symbol/timeframe access
            return {
                "cmd": cmd,
                "attempt": attempt + 1,
                "due": time.monotonic() + 1.0,
                "sig": None,
            }
        if start_pos > 0:
            emit(
                {
                    "type": "bars",
                    "request_id": req_id,
                    "symbol": req_symbol,
                    "timeframe": tf_str,
                    "digits": digits,
                    "start_pos": start_pos,
                    "has_more": False,
                    "bars": [],
                }
            )
            return None
        err = mt5.last_error()
        emit_error(f"No {tf_str} candles available for {req_symbol}: {err}", req_id)
        return None

    sig = (len(bars), bars[0]["time"], bars[-1]["time"])
    emit(
        {
            "type": "bars",
            "request_id": req_id,
            "symbol": req_symbol,
            "timeframe": tf_str,
            "digits": digits,
            "start_pos": start_pos,
            "has_more": has_more,
            "bars": bars,
        }
    )

    # For initial chart loads, verify once after 1.3s in case MT5 filled a background .hcc gap
    if start_pos == 0 and attempt == 0:
        return {
            "cmd": cmd,
            "attempt": 1,
            "due": time.monotonic() + 1.3,
            "sig": sig,
        }
    return None


def send_trade_result(req_id: str, result: Any, fallback_msg: str) -> None:
    if result is None:
        err = mt5.last_error()
        emit(
            {
                "type": "trade_result",
                "request_id": req_id,
                "ok": False,
                "retcode": 0,
                "deal": 0,
                "order": 0,
                "price": 0.0,
                "volume": 0.0,
                "comment": f"{fallback_msg}: {err}",
            }
        )
        return

    ok = result.retcode in SUCCESS_RETCODES
    emit(
        {
            "type": "trade_result",
            "request_id": req_id,
            "ok": ok,
            "retcode": int(result.retcode),
            "deal": int(getattr(result, "deal", 0) or 0),
            "order": int(getattr(result, "order", 0) or 0),
            "price": float(getattr(result, "price", 0.0) or 0.0),
            "volume": float(getattr(result, "volume", 0.0) or 0.0),
            "comment": str(getattr(result, "comment", "") or ""),
        }
    )


def _symbol_digits(symbol: str) -> int:
    info = mt5.symbol_info(symbol)
    return int(info.digits) if info else 5


def _round_price(symbol: str, value: float, digits: int | None = None) -> float:
    if value <= 0:
        return 0.0
    d = int(digits) if digits is not None and int(digits) >= 0 else _symbol_digits(symbol)
    return round(float(value), d)


def _position_needs_sltp(pos_ticket: int, symbol: str, sl: float, tp: float) -> bool:
    if sl <= 0 and tp <= 0:
        return False
    plist = mt5.positions_get(ticket=pos_ticket) or ()
    if not plist:
        return True
    p = plist[0]
    info = mt5.symbol_info(symbol)
    point = float(info.point) if info and info.point > 0 else 1e-5
    eps = max(point * 0.5, 1e-7)
    return (sl > 0 and abs(float(p.sl) - sl) > eps) or (tp > 0 and abs(float(p.tp) - tp) > eps)


def _sync_all_state(force: bool = False) -> None:
    send_account(force=force)
    send_positions(force=force)
    send_orders(force=force)
    send_exposure(force=force)


def _find_opened_position_ticket(symbol: str, result: Any) -> int | None:
    order_id = int(getattr(result, "order", 0) or 0)
    deal_id = int(getattr(result, "deal", 0) or 0)
    for _ in range(12):
        positions = mt5.positions_get(symbol=symbol) or ()
        for p in positions:
            if int(p.ticket) == order_id or (deal_id > 0 and int(getattr(p, "identifier", 0) or 0) == deal_id):
                return int(p.ticket)
        # Fallback: newest position on this symbol matching our magic number
        magic_matches = [p for p in positions if int(getattr(p, "magic", 0) or 0) == MAGIC_NUMBER]
        if magic_matches:
            newest = max(magic_matches, key=lambda p: int(getattr(p, "time_msc", 0) or p.time))
            return int(newest.ticket)
        time.sleep(0.05)
    return None


def _attach_sltp_to_position(pos_ticket: int, symbol: str, sl: float, tp: float) -> Any:
    request = {
        "action": mt5.TRADE_ACTION_SLTP,
        "position": pos_ticket,
        "symbol": symbol,
        "sl": sl,
        "tp": tp,
    }
    return mt5.order_send(request)


def handle_place_order(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    symbol = _resolve_symbol(str(cmd.get("symbol", "EURUSD")))
    side = str(cmd.get("side", "BUY")).upper()
    kind = str(cmd.get("order_kind", "MARKET")).upper()
    volume = float(cmd.get("volume", 0.01))
    price = _round_price(symbol, float(cmd.get("price", 0.0)))
    sl = _round_price(symbol, float(cmd.get("sl", 0.0)))
    tp = _round_price(symbol, float(cmd.get("tp", 0.0)))
    comment = str(cmd.get("comment", "AdvancedMetaUI"))[:31]

    mt5.symbol_select(symbol, True)
    sym_info = mt5.symbol_info(symbol)
    if sym_info is not None:
        v_min = float(getattr(sym_info, "volume_min", 0.01) or 0.01)
        v_max = float(getattr(sym_info, "volume_max", 100.0) or 100.0)
        v_step = float(getattr(sym_info, "volume_step", 0.01) or 0.01)
        if v_step > 0:
            steps = round((max(volume, v_min) - v_min) / v_step)
            volume = round(min(v_max, v_min + steps * v_step), 8)
    tick = mt5.symbol_info_tick(symbol)
    filling = infer_filling_mode(symbol)
    exemode = getattr(sym_info, "trade_exemode", None) if sym_info is not None else None

    if kind == "MARKET":
        if tick is None:
            emit_error(f"No live tick for {symbol}", req_id)
            return
        order_type = mt5.ORDER_TYPE_BUY if side == "BUY" else mt5.ORDER_TYPE_SELL
        exec_price = float(tick.ask if side == "BUY" else tick.bid)
        base_request: dict[str, Any] = {
            "action": mt5.TRADE_ACTION_DEAL,
            "symbol": symbol,
            "volume": volume,
            "type": order_type,
            "price": exec_price,
            "deviation": SLIPPAGE_POINTS,
            "magic": MAGIC_NUMBER,
            "comment": comment,
            "type_time": mt5.ORDER_TIME_GTC,
            "type_filling": filling,
        }
        has_stops = sl > 0 or tp > 0
        # Market Execution accounts (e.g. ECN/prop brokers) require SL/TP via TRADE_ACTION_SLTP after fill
        two_step = has_stops and exemode == mt5.SYMBOL_TRADE_EXECUTION_MARKET
        req = dict(base_request)
        if has_stops and not two_step:
            if sl > 0:
                req["sl"] = sl
            if tp > 0:
                req["tp"] = tp

        result = mt5.order_send(req)
        if (
            not two_step
            and has_stops
            and result is not None
            and result.retcode == mt5.TRADE_RETCODE_INVALID_STOPS
        ):
            # Fallback: open market position cleanly, then attach SL/TP
            two_step = True
            result = mt5.order_send(dict(base_request))

        sltp_err = ""
        if has_stops and result is not None and result.retcode in SUCCESS_RETCODES:
            pos_ticket = _find_opened_position_ticket(symbol, result)
            if pos_ticket is not None:
                if two_step or _position_needs_sltp(pos_ticket, symbol, sl, tp):
                    sltp_res = _attach_sltp_to_position(pos_ticket, symbol, sl, tp)
                    if sltp_res is None or sltp_res.retcode not in SUCCESS_RETCODES:
                        err_detail = mt5.last_error() if sltp_res is None else f"{sltp_res.retcode} {sltp_res.comment}"
                        sltp_err = f"Position #{pos_ticket} opened, but SL/TP attach failed: {err_detail}"
            elif two_step:
                sltp_err = "Market order filled, but position ticket not yet visible to attach SL/TP"

        if sltp_err:
            emit(
                {
                    "type": "trade_result",
                    "request_id": req_id,
                    "ok": False,
                    "retcode": int(result.retcode) if result is not None else 0,
                    "deal": int(getattr(result, "deal", 0) or 0) if result is not None else 0,
                    "order": int(getattr(result, "order", 0) or 0) if result is not None else 0,
                    "price": float(getattr(result, "price", 0.0) or 0.0) if result is not None else 0.0,
                    "volume": float(getattr(result, "volume", 0.0) or 0.0) if result is not None else 0.0,
                    "comment": sltp_err,
                }
            )
            return

        send_trade_result(req_id, result, "order_send returned None")
        return

    if kind == "LIMIT":
        order_type = (
            mt5.ORDER_TYPE_BUY_LIMIT if side == "BUY" else mt5.ORDER_TYPE_SELL_LIMIT
        )
    else:
        order_type = (
            mt5.ORDER_TYPE_BUY_STOP if side == "BUY" else mt5.ORDER_TYPE_SELL_STOP
        )
    request: dict[str, Any] = {
        "action": mt5.TRADE_ACTION_PENDING,
        "symbol": symbol,
        "volume": volume,
        "type": order_type,
        "price": price,
        "deviation": SLIPPAGE_POINTS,
        "magic": MAGIC_NUMBER,
        "comment": comment,
        "type_time": mt5.ORDER_TIME_GTC,
        "type_filling": filling,
    }
    if sl > 0:
        request["sl"] = sl
    if tp > 0:
        request["tp"] = tp

    result = mt5.order_send(request)
    send_trade_result(req_id, result, "order_send returned None")


def handle_modify_position(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    ticket = int(cmd.get("ticket", 0))
    sl = float(cmd.get("sl", 0.0))
    tp = float(cmd.get("tp", 0.0))

    pos_list = mt5.positions_get(ticket=ticket)
    if not pos_list:
        emit_error(f"Position #{ticket} not found", req_id)
        return
    pos = pos_list[0]

    result = _attach_sltp_to_position(
        ticket,
        pos.symbol,
        _round_price(pos.symbol, sl),
        _round_price(pos.symbol, tp),
    )
    send_trade_result(req_id, result, "modify position returned None")


def handle_modify_order(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    ticket = int(cmd.get("ticket", 0))
    price = float(cmd.get("price", 0.0))
    sl = float(cmd.get("sl", 0.0))
    tp = float(cmd.get("tp", 0.0))

    ord_list = mt5.orders_get(ticket=ticket)
    if not ord_list:
        emit_error(f"Pending order #{ticket} not found", req_id)
        return
    ord_obj = ord_list[0]

    new_price = _round_price(
        ord_obj.symbol,
        price if price > 0 else float(ord_obj.price_open),
    )
    request: dict[str, Any] = {
        "action": mt5.TRADE_ACTION_MODIFY,
        "order": ticket,
        "symbol": ord_obj.symbol,
        "price": new_price,
        "sl": _round_price(ord_obj.symbol, sl),
        "tp": _round_price(ord_obj.symbol, tp),
        "type_time": int(getattr(ord_obj, "type_time", mt5.ORDER_TIME_GTC)),
    }
    exp = int(getattr(ord_obj, "time_expiration", 0) or 0)
    if exp > 0:
        request["expiration"] = exp
    result = mt5.order_send(request)
    send_trade_result(req_id, result, "modify order returned None")


def handle_close_position(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    ticket = int(cmd.get("ticket", 0))
    req_vol = float(cmd.get("volume", 0.0))

    pos_list = mt5.positions_get(ticket=ticket)
    if not pos_list:
        emit_error(f"Position #{ticket} not found", req_id)
        return
    pos = pos_list[0]

    tick = mt5.symbol_info_tick(pos.symbol)
    if tick is None:
        emit_error(f"No live tick for {pos.symbol}", req_id)
        return

    is_buy = pos.type == mt5.POSITION_TYPE_BUY
    close_type = mt5.ORDER_TYPE_SELL if is_buy else mt5.ORDER_TYPE_BUY
    close_price = float(tick.bid if is_buy else tick.ask)
    close_vol = req_vol if req_vol > 0 else float(pos.volume)

    request = {
        "action": mt5.TRADE_ACTION_DEAL,
        "position": ticket,
        "symbol": pos.symbol,
        "volume": close_vol,
        "type": close_type,
        "price": close_price,
        "deviation": SLIPPAGE_POINTS,
        "magic": MAGIC_NUMBER,
        "comment": "Close AdvancedMetaUI",
        "type_time": mt5.ORDER_TIME_GTC,
        "type_filling": infer_filling_mode(pos.symbol),
    }
    result = mt5.order_send(request)
    send_trade_result(req_id, result, "close position returned None")


def handle_cancel_order(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    ticket = int(cmd.get("ticket", 0))
    request = {
        "action": mt5.TRADE_ACTION_REMOVE,
        "order": ticket,
    }
    result = mt5.order_send(request)
    send_trade_result(req_id, result, "cancel order returned None")


def _deal_dict(d: Any) -> dict[str, Any]:
    return {
        "ticket": int(d.ticket),
        "order": int(d.order),
        "position_id": int(getattr(d, "position_id", 0) or 0),
        "time": int(d.time),
        "symbol": str(d.symbol or ""),
        "deal_type": DEAL_TYPE_NAMES.get(d.type, str(d.type)),
        "entry": DEAL_ENTRY_NAMES.get(d.entry, str(d.entry)),
        "volume": float(d.volume),
        "price": float(d.price),
        "commission": round(float(d.commission), 2),
        "swap": round(float(d.swap), 2),
        "profit": round(float(d.profit), 2),
        "fee": round(float(d.fee), 2),
        "comment": str(d.comment or ""),
    }


def handle_get_deals(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    deals_raw = mt5.history_deals_get(int(cmd.get("from_ts", 0)), int(cmd.get("to_ts", 0)))
    if deals_raw is None:
        emit_error(f"history_deals_get failed: {mt5.last_error()}", req_id)
        return
    emit(
        {
            "type": "history",
            "request_id": req_id,
            "deals": [_deal_dict(d) for d in reversed(deals_raw)],
            "orders": [],
        }
    )


def handle_get_history(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    days = int(cmd.get("days", 30))
    now_dt = datetime.now()
    if days == 0:
        from_dt = datetime(now_dt.year, now_dt.month, now_dt.day)
    else:
        from_dt = now_dt - timedelta(days=max(1, days))
    to_dt = now_dt + timedelta(days=2)

    deals_raw = mt5.history_deals_get(from_dt, to_dt) or ()
    orders_raw = mt5.history_orders_get(from_dt, to_dt) or ()

    deals = [_deal_dict(d) for d in reversed(deals_raw)]

    orders = []
    for o in reversed(orders_raw):
        orders.append(
            {
                "ticket": int(o.ticket),
                "time_setup": int(o.time_setup),
                "time_done": int(o.time_done),
                "symbol": str(o.symbol or ""),
                "order_type": ORDER_TYPE_NAMES.get(o.type, str(o.type)),
                "state": ORDER_STATE_NAMES.get(o.state, str(o.state)),
                "volume": float(o.volume_initial),
                "price": float(o.price_open or o.price_current or 0.0),
                "sl": float(o.sl),
                "tp": float(o.tp),
                "comment": str(o.comment or ""),
            }
        )

    emit(
        {
            "type": "history",
            "request_id": req_id,
            "deals": deals[:500],
            "orders": orders[:500],
        }
    )


def _fetch_news_worker(req_id: str) -> None:
    try:
        req = urllib.request.Request(
            "https://www.investing.com/rss/news_1.rss",
            headers={"User-Agent": "Mozilla/5.0"},
        )
        with urllib.request.urlopen(req, timeout=8) as resp:
            raw = resp.read()
        root = ET.fromstring(raw)
        items = []
        for el in root.findall("./channel/item")[:40]:
            items.append(
                {
                    "title": (el.findtext("title") or "").strip(),
                    "link": (el.findtext("link") or "").strip(),
                    "pub_date": (el.findtext("pubDate") or "").strip(),
                    "source": (el.findtext("author") or "Investing.com").strip(),
                }
            )
        emit({"type": "news", "request_id": req_id, "items": items, "error": ""})
    except Exception as exc:
        emit({"type": "news", "request_id": req_id, "items": [], "error": str(exc)})


def _fetch_calendar_worker(req_id: str) -> None:
    try:
        req = urllib.request.Request(
            "https://nfs.faireconomy.media/ff_calendar_thisweek.json",
            headers={"User-Agent": "Mozilla/5.0"},
        )
        with urllib.request.urlopen(req, timeout=8) as resp:
            raw = json.loads(resp.read().decode("utf-8"))
        items = []
        for ev in raw:
            items.append(
                {
                    "title": str(ev.get("title", "")),
                    "country": str(ev.get("country", "")),
                    "date": str(ev.get("date", "")),
                    "impact": str(ev.get("impact", "")),
                    "forecast": str(ev.get("forecast", "")),
                    "previous": str(ev.get("previous", "")),
                }
            )
        emit({"type": "calendar", "request_id": req_id, "items": items, "error": ""})
    except Exception as exc:
        emit({"type": "calendar", "request_id": req_id, "items": [], "error": str(exc)})


def handle_get_codebase(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    term = mt5.terminal_info()
    items = []
    if term and getattr(term, "data_path", ""):
        mql5_dir = os.path.join(term.data_path, "MQL5")
        for category in ("Experts", "Indicators", "Scripts"):
            base_dir = os.path.join(mql5_dir, category)
            if not os.path.isdir(base_dir):
                continue
            for root_dir, _, files in os.walk(base_dir):
                for fname in files:
                    ext = os.path.splitext(fname)[1].lower()
                    if ext not in (".mq5", ".ex5"):
                        continue
                    full = os.path.join(root_dir, fname)
                    try:
                        st = os.stat(full)
                        rel = os.path.relpath(full, base_dir)
                        items.append(
                            {
                                "name": os.path.splitext(fname)[0],
                                "category": category,
                                "kind": ext.lstrip(".").upper(),
                                "rel_path": rel,
                                "size_bytes": int(st.st_size),
                                "modified": int(st.st_mtime),
                            }
                        )
                    except OSError:
                        continue
    items.sort(key=lambda x: (x["category"], x["name"].lower()))
    emit({"type": "codebase", "request_id": req_id, "items": items[:400]})


def _read_mt5_log_folder(folder: str, limit: int) -> list[dict[str, str]]:
    if not os.path.isdir(folder):
        return []
    files = glob.glob(os.path.join(folder, "*.log"))
    if not files:
        return []
    latest = max(files, key=os.path.getmtime)
    try:
        raw = open(latest, "rb").read()
    except OSError:
        return []

    if raw.startswith(b"\xff\xfe"):
        text = raw[2:].decode("utf-16-le", errors="ignore")
    elif raw.startswith(b"\xfe\xff"):
        text = raw[2:].decode("utf-16-be", errors="ignore")
    else:
        text = raw.decode("utf-8", errors="ignore")

    lines = [ln for ln in text.splitlines() if ln.strip()][-limit:]
    parsed = []
    for ln in reversed(lines):
        parts = ln.split("\t")
        if len(parts) >= 5:
            parsed.append(
                {
                    "time": parts[2].strip(),
                    "source": parts[3].strip(),
                    "message": "\t".join(parts[4:]).strip(),
                }
            )
        else:
            parsed.append({"time": "", "source": "MT5", "message": ln.strip()})
    return parsed


def handle_get_symbol_info(cmd: dict[str, Any]) -> None:
    """On-demand tick_value/tick_size/volume spec for risk-based lot sizing (e.g. the
    trade Setup tool) -- mirrors the --rpc mode's `op == "symbol_info"` handler, but
    emits a SymbolSpec event on the normal telemetry stream instead of an RPC reply."""
    req_id = str(cmd.get("request_id", ""))
    req_symbol = str(cmd.get("symbol", ""))
    symbol = _resolve_symbol(req_symbol)
    mt5.symbol_select(symbol, True)
    si = mt5.symbol_info(symbol)
    if si is None:
        emit_error(f"symbol_info None for {req_symbol}", req_id)
        return
    emit(
        {
            "type": "symbol_spec",
            "request_id": req_id,
            "symbol": req_symbol,
            "digits": int(si.digits),
            "tick_value": float(getattr(si, "trade_tick_value", 0.0) or 0.0),
            "tick_size": float(getattr(si, "trade_tick_size", 0.0) or getattr(si, "point", 0.0) or 0.0),
            "volume_min": float(si.volume_min),
            "volume_max": float(si.volume_max),
            "volume_step": float(si.volume_step),
        }
    )


def handle_get_terminal_logs(cmd: dict[str, Any]) -> None:
    req_id = str(cmd.get("request_id", ""))
    limit = max(20, min(300, int(cmd.get("limit", 120))))
    term = mt5.terminal_info()
    experts: list[dict[str, str]] = []
    journal: list[dict[str, str]] = []
    if term and getattr(term, "data_path", ""):
        experts = _read_mt5_log_folder(os.path.join(term.data_path, "MQL5", "Logs"), limit)
        journal = _read_mt5_log_folder(os.path.join(term.data_path, "Logs"), limit)
    emit(
        {
            "type": "terminal_logs",
            "request_id": req_id,
            "experts": experts,
            "journal": journal,
        }
    )


def connect_mt5(terminal_path: str | None, emit_state: bool = True) -> tuple[bool, str]:
    kwargs: dict[str, Any] = {"timeout": 8000}
    if terminal_path:
        kwargs["path"] = terminal_path

    if not mt5.initialize(**kwargs):
        err = mt5.last_error()
        if terminal_path:
            kwargs_portable = dict(kwargs)
            kwargs_portable["portable"] = True
            if mt5.initialize(**kwargs_portable):
                err = None
        if err is not None:
            return False, f"mt5.initialize failed: {err}"

    if emit_state:
        if not send_hello():
            err = mt5.last_error()
            mt5.shutdown()
            return False, f"MT5 initialized but no active account logged in ({err})"
    elif mt5.account_info() is None:
        err = mt5.last_error()
        mt5.shutdown()
        return False, f"MT5 initialized but no active account logged in ({err})"

    _last_emitted.clear()
    _agg_cursors.clear()
    _symbol_aliases.clear()
    if emit_state:
        send_account(force=True)
        send_positions(force=True)
        send_orders(force=True)
        send_exposure(force=True)
    return True, ""


def main() -> None:
    terminal_path: str | None = os.environ.get("MT5_TERMINAL_PATH") or None
    cmd_queue: queue.Queue[dict[str, Any] | None] = queue.Queue()
    reader = threading.Thread(target=stdin_reader, args=(cmd_queue,), daemon=True)
    reader.start()

    connected = False
    telemetry_enabled = True
    last_attempt = 0.0
    last_state_sync = 0.0
    post_trade_sync_until = 0.0
    last_err_reported = ""
    subscribed: list[str] = ["EURUSD"]
    last_tick_msc: dict[str, int] = {}
    pending_bar_sync: dict[tuple[str, str, int], dict[str, Any]] = {}
    deferred_cmds: list[dict[str, Any]] = []

    emit({"type": "ipc_status", "connected": False, "terminal_path": terminal_path or ""})

    while True:
        # 1. Drain queued commands from Rust
        while True:
            try:
                cmd = cmd_queue.get_nowait()
            except queue.Empty:
                break

            if cmd is None:
                if connected:
                    mt5.shutdown()
                return

            ctype = cmd.get("type", "")
            if ctype == "ping":
                emit({"type": "pong", "ts": int(time.time() * 1000)})
                continue

            if ctype == "set_telemetry_enabled":
                telemetry_enabled = bool(cmd.get("enabled", True))
                if telemetry_enabled and connected:
                    last_state_sync = 0.0
                    _sync_all_state(force=True)
                continue

            if ctype == "select_terminal":
                new_path = str(cmd.get("path", "")).strip() or None
                if new_path != terminal_path or not connected:
                    terminal_path = new_path
                    pending_bar_sync.clear()
                    deferred_cmds.clear()
                    if connected:
                        mt5.shutdown()
                        connected = False
                        if telemetry_enabled:
                            emit({"type": "ipc_status", "connected": False, "terminal_path": terminal_path or ""})
                    last_attempt = 0.0
                    last_err_reported = ""
                continue

            if ctype == "subscribe":
                syms = [str(s) for s in cmd.get("symbols", []) if str(s).strip()]
                if connected:
                    active_syms = []
                    for sym in syms:
                        resolved = _resolve_symbol(sym)
                        if mt5.symbol_info(resolved) is None:
                            continue
                        active_syms.append(sym)
                        t = mt5.symbol_info_tick(resolved)
                        if t is not None:
                            last_tick_msc[sym] = int(t.time_msc)
                            send_tick(sym, t)
                    subscribed = active_syms
                elif syms:
                    subscribed = syms
                continue

            if ctype == "get_news":
                threading.Thread(
                    target=_fetch_news_worker,
                    args=(str(cmd.get("request_id", "")),),
                    daemon=True,
                ).start()
                continue

            if ctype == "get_calendar":
                threading.Thread(
                    target=_fetch_calendar_worker,
                    args=(str(cmd.get("request_id", "")),),
                    daemon=True,
                ).start()
                continue

            if not connected:
                if ctype in ("get_bars", "get_history", "get_deals", "get_codebase", "get_terminal_logs", "get_symbol_info", "sync_state"):
                    if len(deferred_cmds) >= 24:
                        deferred_cmds.pop(0)
                    deferred_cmds.append(cmd)
                else:
                    emit_error(
                        "MT5 Python IPC is not connected yet. Ensure MetaTrader 5 is open and logged in.",
                        str(cmd.get("request_id", "")),
                    )
                continue

            try:
                if ctype == "get_bars":
                    follow_up = handle_get_bars(cmd, attempt=0)
                    key = (
                        str(cmd.get("symbol", "")),
                        str(cmd.get("timeframe", "")),
                        max(0, int(cmd.get("start_pos", 0))),
                    )
                    if follow_up is not None:
                        pending_bar_sync[key] = follow_up
                        while len(pending_bar_sync) > 8:
                            pending_bar_sync.pop(next(iter(pending_bar_sync)))
                    else:
                        pending_bar_sync.pop(key, None)
                elif ctype == "get_history":
                    handle_get_history(cmd)
                elif ctype == "get_deals":
                    handle_get_deals(cmd)
                elif ctype == "get_codebase":
                    handle_get_codebase(cmd)
                elif ctype == "get_terminal_logs":
                    handle_get_terminal_logs(cmd)
                elif ctype == "get_symbol_info":
                    handle_get_symbol_info(cmd)
                elif ctype == "place_order":
                    handle_place_order(cmd)
                    _sync_all_state()
                    post_trade_sync_until = time.monotonic() + 2.5
                elif ctype == "modify_position":
                    handle_modify_position(cmd)
                    _sync_all_state()
                    post_trade_sync_until = time.monotonic() + 2.5
                elif ctype == "modify_order":
                    handle_modify_order(cmd)
                    _sync_all_state()
                    post_trade_sync_until = time.monotonic() + 2.5
                elif ctype == "close_position":
                    handle_close_position(cmd)
                    _sync_all_state()
                    post_trade_sync_until = time.monotonic() + 2.5
                elif ctype == "cancel_order":
                    handle_cancel_order(cmd)
                    _sync_all_state()
                    post_trade_sync_until = time.monotonic() + 2.5
                elif ctype == "sync_state":
                    _sync_all_state(force=True)
            except Exception as exc:
                emit_error(f"{ctype} failed: {exc}", str(cmd.get("request_id", "")))

        now = time.monotonic()

        # 2. Connect / reconnect MT5 IPC if needed
        if not connected:
            if now - last_attempt >= RECONNECT_SEC:
                last_attempt = now
                ok, err_msg = connect_mt5(terminal_path, emit_state=telemetry_enabled)
                if ok:
                    connected = True
                    last_err_reported = ""
                    last_state_sync = now
                    if telemetry_enabled:
                        emit(
                            {
                                "type": "ipc_status",
                                "connected": True,
                                "terminal_path": terminal_path or "",
                            }
                        )
                    active_syms = []
                    for sym in subscribed:
                        resolved = _resolve_symbol(sym)
                        if mt5.symbol_info(resolved) is None:
                            continue
                        active_syms.append(sym)
                        if telemetry_enabled:
                            t = mt5.symbol_info_tick(resolved)
                            if t is not None:
                                last_tick_msc[sym] = int(t.time_msc)
                                send_tick(sym, t)
                    subscribed = active_syms
                    for pending_cmd in deferred_cmds:
                        cmd_queue.put(pending_cmd)
                    deferred_cmds.clear()
                else:
                    if telemetry_enabled and err_msg != last_err_reported:
                        last_err_reported = err_msg
                        emit_error(err_msg)
                    for pending_cmd in deferred_cmds:
                        emit_error(err_msg, str(pending_cmd.get("request_id", "")))
                    deferred_cmds.clear()
            time.sleep(0.1)
            continue

        # 3. Poll subscribed ticks (only when Python owns primary telemetry)
        if telemetry_enabled:
            for sym in subscribed:
                resolved = _symbol_aliases.get(sym.lower(), sym)
                tick = mt5.symbol_info_tick(resolved)
                if tick is not None:
                    ts = int(tick.time_msc)
                    if ts != last_tick_msc.get(sym):
                        last_tick_msc[sym] = ts
                        send_tick(sym, tick)

        # 3b. Re-verify initial history loads once MT5 finishes background .hcc sync
        for key in list(pending_bar_sync.keys()):
            task = pending_bar_sync[key]
            if now < task["due"]:
                continue
            pending_bar_sync.pop(key, None)
            cmd = task["cmd"]
            prev_sig = task["sig"]
            attempt = task["attempt"]
            if prev_sig is None:
                next_task = handle_get_bars(cmd, attempt=attempt)
                if next_task is not None:
                    pending_bar_sync[key] = next_task
            else:
                req_sym = str(cmd.get("symbol", "EURUSD"))
                sym = _resolve_symbol(req_sym)
                tf_str = str(cmd.get("timeframe", "M15"))
                count = max(10, min(5000, int(cmd.get("count", 500))))
                sym_info = mt5.symbol_info(sym)
                if sym_info is not None:
                    digits = int(sym_info.digits)
                    bars, has_more = _fetch_bars_for_timeframe(sym, tf_str, 0, count, digits)
                    if bars:
                        new_sig = (len(bars), bars[0]["time"], bars[-1]["time"])
                        if new_sig != prev_sig:
                            emit(
                                {
                                    "type": "bars",
                                    "request_id": str(cmd.get("request_id", "")),
                                    "symbol": req_sym,
                                    "timeframe": tf_str,
                                    "digits": digits,
                                    "start_pos": 0,
                                    "has_more": has_more,
                                    "bars": bars,
                                }
                            )

        # 4. Periodic account, positions, orders sync + connection health check
        poll_interval = FAST_POST_TRADE_POLL_SEC if now < post_trade_sync_until else STATE_POLL_SEC
        if telemetry_enabled and now - last_state_sync >= poll_interval:
            last_state_sync = now
            if not send_account():
                connected = False
                mt5.shutdown()
                emit(
                    {
                        "type": "ipc_status",
                        "connected": False,
                        "terminal_path": terminal_path or "",
                    }
                )
                emit_error("Lost IPC connection to MetaTrader 5 terminal. Retrying...")
                continue
            send_positions()
            send_orders()
            send_exposure()

        time.sleep(TICK_POLL_SEC)


def _rpc_filling_candidates(symbol: str) -> list[int]:
    info = mt5.symbol_info(symbol)
    pref = infer_filling_mode(symbol)
    candidates = [pref]
    if info is not None:
        fm = int(getattr(info, "filling_mode", 0) or 0)
        if fm & 1 and mt5.ORDER_FILLING_FOK not in candidates:
            candidates.append(mt5.ORDER_FILLING_FOK)
        if fm & 2 and mt5.ORDER_FILLING_IOC not in candidates:
            candidates.append(mt5.ORDER_FILLING_IOC)
    for m in (mt5.ORDER_FILLING_FOK, mt5.ORDER_FILLING_IOC, mt5.ORDER_FILLING_RETURN):
        if m not in candidates:
            candidates.append(m)
    return candidates


def _rpc_order_send_with_filling(request: dict[str, Any], symbol: str) -> Any:
    last_res = None
    for fill in _rpc_filling_candidates(symbol):
        req = dict(request)
        req["type_filling"] = fill
        res = mt5.order_send(req)
        last_res = res
        if res is None:
            continue
        if res.retcode in SUCCESS_RETCODES:
            return res
        if res.retcode != mt5.TRADE_RETCODE_INVALID_FILL:
            return res
    return last_res


def _rpc_trade_resp(
    res: Any,
    err_label: str,
    pos_id: int = 0,
    sl: float = 0.0,
    tp: float = 0.0,
) -> dict[str, Any]:
    if res is None:
        return {"ok": False, "retcode": 0, "ret_comment": "", "error": f"{err_label}: {mt5.last_error()}", "pos_id": 0, "order": 0, "sl": sl, "tp": tp}
    ok = res.retcode in SUCCESS_RETCODES
    return {
        "ok": ok,
        "retcode": int(res.retcode),
        "ret_comment": str(getattr(res, "comment", "") or ""),
        "error": "" if ok else f"retcode={res.retcode}: {getattr(res, 'comment', '')}",
        "pos_id": int(pos_id),
        "order": int(getattr(res, "order", 0) or 0),
        "sl": float(sl),
        "tp": float(tp),
    }


def _rpc_serialize_positions_orders() -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    positions = [
        {
            "pos_id": int(getattr(p, "identifier", 0) or p.ticket),
            "ticket": int(p.ticket),
            "symbol": str(p.symbol),
            "pos_type": int(p.type),
            "volume": float(p.volume),
            "open_price": float(p.price_open),
            "current_price": float(p.price_current),
            "sl": float(p.sl),
            "tp": float(p.tp),
            "swap": round(float(p.swap), 2),
            "profit": round(float(p.profit), 2),
            "open_time": int(p.time),
            "magic": int(getattr(p, "magic", 0) or 0),
            "comment": str(p.comment or ""),
        }
        for p in (mt5.positions_get() or ())
    ]
    orders = [
        {
            "ticket": int(o.ticket),
            "symbol": str(o.symbol),
            "ord_type": int(o.type),
            "volume": float(o.volume_current),
            "open_price": float(o.price_open),
            "sl": float(o.sl),
            "tp": float(o.tp),
            "setup_time": int(o.time_setup),
            "expiration": int(getattr(o, "time_expiration", 0) or 0),
            "magic": int(getattr(o, "magic", 0) or 0),
            "comment": str(o.comment or ""),
        }
        for o in (mt5.orders_get() or ())
    ]
    return positions, orders


def _rpc_dispatch(req: dict[str, Any]) -> dict[str, Any]:
    op = str(req.get("op", ""))
    if op == "positions_orders":
        positions, orders = _rpc_serialize_positions_orders()
        return {"ok": True, "positions": positions, "orders": orders}

    if op == "snapshot":
        acct = mt5.account_info()
        if acct is None:
            return {"ok": False, "error": f"account_info None: {mt5.last_error()}"}
        term = mt5.terminal_info()
        positions, orders = _rpc_serialize_positions_orders()
        return {
            "ok": True,
            "account": {
                "login": int(acct.login),
                "balance": float(acct.balance),
                "equity": float(acct.equity),
                "margin": float(acct.margin),
                "margin_free": float(acct.margin_free),
                "profit": float(acct.profit),
                "leverage": int(acct.leverage),
                "currency": str(acct.currency or "USD"),
                "company": str(acct.company or ""),
                "trade_allowed": bool(getattr(acct, "trade_allowed", False)),
            },
            "terminal": {
                "connected": bool(getattr(term, "connected", False)) if term else False,
                "trade_allowed": bool(getattr(term, "trade_allowed", False)) if term else False,
                "path": str(getattr(term, "path", "") or "") if term else "",
                "data_path": str(getattr(term, "data_path", "") or "") if term else "",
            },
            "positions": positions,
            "orders": orders,
        }

    if op == "list_symbols":
        syms = [s.name for s in (mt5.symbols_get() or ())]
        return {"ok": True, "symbols": syms}

    if op == "symbol_select":
        sym = str(req.get("symbol", ""))
        enable = bool(req.get("enable", True))
        return {"ok": bool(mt5.symbol_select(sym, enable))}

    if op == "symbol_info":
        sym = str(req.get("symbol", ""))
        mt5.symbol_select(sym, True)
        si = mt5.symbol_info(sym)
        if si is None:
            return {"ok": False, "error": f"symbol_info None for {sym}"}
        tick = mt5.symbol_info_tick(sym)
        return {
            "ok": True,
            "symbol": {
                "name": str(si.name),
                "digits": int(si.digits),
                "point": float(si.point),
                "tick_value": float(getattr(si, "trade_tick_value", 0.0) or 0.0),
                "tick_size": float(getattr(si, "trade_tick_size", 0.0) or getattr(si, "point", 0.0) or 0.0),
                "volume_min": float(si.volume_min),
                "volume_max": float(si.volume_max),
                "volume_step": float(si.volume_step),
                "filling_mode": int(getattr(si, "filling_mode", 0) or 0),
                "bid": float(tick.bid) if tick else 0.0,
                "ask": float(tick.ask) if tick else 0.0,
                "tick_time": int(tick.time) if tick else 0,
            },
        }

    if op == "symbol_tick":
        sym = str(req.get("symbol", ""))
        tick = mt5.symbol_info_tick(sym)
        if tick is None:
            return {"ok": False, "error": f"No live tick for {sym}"}
        return {
            "ok": True,
            "tick": {
                "symbol": sym,
                "bid": float(tick.bid),
                "ask": float(tick.ask),
                "last": float(getattr(tick, "last", 0.0) or 0.0),
                "volume": int(getattr(tick, "volume", 0) or 0),
                "time_msc": int(getattr(tick, "time_msc", 0) or int(tick.time) * 1000),
            },
        }

    if op == "open_market":
        sym = str(req.get("symbol", ""))
        pos_type = int(req.get("pos_type", 0))
        vol = float(req.get("volume", 0.01))
        sl = _round_price(sym, float(req.get("sl", 0.0)))
        tp = _round_price(sym, float(req.get("tp", 0.0)))
        dev = int(req.get("deviation", 30))
        magic = int(req.get("magic", MAGIC_NUMBER))
        comment = str(req.get("comment", ""))[:31]
        mt5.symbol_select(sym, True)
        tick = mt5.symbol_info_tick(sym)
        if tick is None:
            return {"ok": False, "retcode": 0, "ret_comment": "", "error": f"No tick for {sym}", "pos_id": 0, "order": 0, "sl": 0.0, "tp": 0.0}
        is_buy = pos_type == 0
        price = float(tick.ask if is_buy else tick.bid)
        base_req: dict[str, Any] = {
            "action": mt5.TRADE_ACTION_DEAL,
            "symbol": sym,
            "volume": vol,
            "type": mt5.ORDER_TYPE_BUY if is_buy else mt5.ORDER_TYPE_SELL,
            "price": price,
            "deviation": dev,
            "magic": magic,
            "comment": comment,
            "type_time": mt5.ORDER_TIME_GTC,
        }
        send_req = dict(base_req)
        if sl > 0:
            send_req["sl"] = sl
        if tp > 0:
            send_req["tp"] = tp
        res = _rpc_order_send_with_filling(send_req, sym)
        if (sl > 0 or tp > 0) and res is not None and res.retcode == mt5.TRADE_RETCODE_INVALID_STOPS:
            res = _rpc_order_send_with_filling(dict(base_req), sym)
        pos_id = 0
        if res is not None and res.retcode in SUCCESS_RETCODES:
            pos_id = int(_find_opened_position_ticket(sym, res) or getattr(res, "order", 0) or 0)
            if (sl > 0 or tp > 0) and pos_id > 0 and _position_needs_sltp(pos_id, sym, sl, tp):
                _attach_sltp_to_position(pos_id, sym, sl, tp)
        return _rpc_trade_resp(res, "open_market", pos_id=pos_id, sl=sl, tp=tp)

    if op == "place_pending":
        sym = str(req.get("symbol", ""))
        ord_type = int(req.get("ord_type", mt5.ORDER_TYPE_BUY_LIMIT))
        vol = float(req.get("volume", 0.01))
        price = _round_price(sym, float(req.get("price", 0.0)))
        sl = _round_price(sym, float(req.get("sl", 0.0)))
        tp = _round_price(sym, float(req.get("tp", 0.0)))
        magic = int(req.get("magic", MAGIC_NUMBER))
        comment = str(req.get("comment", ""))[:31]
        mt5.symbol_select(sym, True)
        request: dict[str, Any] = {
            "action": mt5.TRADE_ACTION_PENDING,
            "symbol": sym,
            "volume": vol,
            "type": ord_type,
            "price": price,
            "magic": magic,
            "comment": comment,
            "type_time": mt5.ORDER_TIME_GTC,
        }
        if sl > 0:
            request["sl"] = sl
        if tp > 0:
            request["tp"] = tp
        res = _rpc_order_send_with_filling(request, sym)
        return _rpc_trade_resp(res, "place_pending", sl=sl, tp=tp)

    if op == "modify_sltp":
        ticket = int(req.get("ticket", 0))
        sym = str(req.get("symbol", ""))
        digits = req.get("digits")
        sl = _round_price(sym, float(req.get("sl", 0.0)), digits)
        tp = _round_price(sym, float(req.get("tp", 0.0)), digits)
        res = _attach_sltp_to_position(ticket, sym, sl, tp)
        return _rpc_trade_resp(res, "modify_sltp", pos_id=ticket, sl=sl, tp=tp)

    if op == "modify_pending":
        ticket = int(req.get("ticket", 0))
        sym = str(req.get("symbol", ""))
        digits = req.get("digits")
        price = _round_price(sym, float(req.get("price", 0.0)), digits)
        sl = _round_price(sym, float(req.get("sl", 0.0)), digits)
        tp = _round_price(sym, float(req.get("tp", 0.0)), digits)
        request = {
            "action": mt5.TRADE_ACTION_MODIFY,
            "order": ticket,
            "symbol": sym,
            "price": price,
            "sl": sl,
            "tp": tp,
            "type_time": mt5.ORDER_TIME_GTC,
        }
        res = mt5.order_send(request)
        return _rpc_trade_resp(res, "modify_pending", sl=sl, tp=tp)

    if op == "close_position":
        ticket = int(req.get("ticket", 0))
        sym = str(req.get("symbol", ""))
        pos_type = int(req.get("pos_type", 0))
        vol = float(req.get("volume", 0.0))
        dev = int(req.get("deviation", 30))
        magic = int(req.get("magic", MAGIC_NUMBER))
        tick = mt5.symbol_info_tick(sym)
        if tick is None:
            return {"ok": False, "retcode": 0, "ret_comment": "", "error": f"No tick for {sym}", "pos_id": 0, "order": 0, "sl": 0.0, "tp": 0.0}
        close_type = mt5.ORDER_TYPE_SELL if pos_type == 0 else mt5.ORDER_TYPE_BUY
        price = float(tick.bid if close_type == mt5.ORDER_TYPE_SELL else tick.ask)
        request = {
            "action": mt5.TRADE_ACTION_DEAL,
            "position": ticket,
            "symbol": sym,
            "volume": vol,
            "type": close_type,
            "price": price,
            "deviation": dev,
            "magic": magic,
            "comment": "Close AMUI",
            "type_time": mt5.ORDER_TIME_GTC,
        }
        res = _rpc_order_send_with_filling(request, sym)
        return _rpc_trade_resp(res, "close_position")

    if op == "cancel_pending":
        ticket = int(req.get("ticket", 0))
        res = mt5.order_send({"action": mt5.TRADE_ACTION_REMOVE, "order": ticket})
        return _rpc_trade_resp(res, "cancel_pending")

    return {"ok": False, "error": f"Unknown rpc op: {op}"}


def run_rpc_mode(args: argparse.Namespace) -> None:
    kwargs: dict[str, Any] = {"timeout": args.timeout, "portable": args.portable}
    if args.path:
        kwargs["path"] = args.path
    if not mt5.initialize(**kwargs):
        if not args.portable:
            kwargs["portable"] = True
            if not mt5.initialize(**kwargs):
                emit({"ok": False, "error": f"mt5.initialize failed: {mt5.last_error()}"})
                sys.exit(2)
        else:
            emit({"ok": False, "error": f"mt5.initialize failed: {mt5.last_error()}"})
            sys.exit(2)

    emit({"ok": True})
    try:
        for raw in sys.stdin:
            line = raw.strip()
            if not line:
                continue
            try:
                req = json.loads(line)
            except Exception as exc:
                emit({"ok": False, "error": f"invalid json: {exc}"})
                continue
            if req.get("op") == "shutdown":
                emit({"ok": True})
                break
            try:
                emit(_rpc_dispatch(req))
            except Exception as exc:
                emit({"ok": False, "error": str(exc)})
    finally:
        mt5.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Advanced Meta UI MT5 worker")
    parser.add_argument("--rpc", action="store_true", help="Run synchronous single-terminal RPC mode")
    parser.add_argument("--path", default="", help="Path to terminal64.exe")
    parser.add_argument("--portable", action="store_true")
    parser.add_argument("--timeout", type=int, default=8000)
    parsed = parser.parse_args()
    if parsed.rpc:
        run_rpc_mode(parsed)
    else:
        main()
