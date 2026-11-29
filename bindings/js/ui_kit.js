/* src/js/ui_kit.js — Tier-2 composable app widgets (`sofuu.uiKit`).
 *
 * Thin execution-layer wrapper over the pure-Rust builders in
 * `crates/sofuu-ui/src/kit/`. Every widget's layout, tokens, composition and
 * state live in Rust; this file only forwards an object literal, adopts the
 * returned Scene IR node, and wires the call site's callbacks to the child ids
 * the Rust builder reports in `handles`.
 *
 * The public API is unchanged from the previous JS implementation, so
 * `examples/ui_kit_gallery.js` and existing apps keep working.
 */
(function () {
  'use strict';

  var g = (typeof globalThis !== 'undefined') ? globalThis : this;
  var sofuu = g.sofuu;
  if (!sofuu || !sofuu.ui) return;
  var u = sofuu.ui;
  if (sofuu.uiKit && sofuu.uiKit._loaded) return;

  var kit = {};
  kit._loaded = true;

  function unwrap(x) {
    if (!x) return null;
    if (typeof x.toNode === 'function') return x.toNode();
    return x;
  }

  function merge(base, extra) {
    var out = {};
    var k;
    for (k in base) if (Object.prototype.hasOwnProperty.call(base, k)) out[k] = base[k];
    if (extra) {
      for (k in extra) if (Object.prototype.hasOwnProperty.call(extra, k)) out[k] = extra[k];
    }
    return out;
  }

  function build(widget, props) {
    var fn = g.__sofuu_ui_kit_build;
    if (typeof fn !== 'function') {
      var missing = new Error(
        'E_KIT_UNAVAILABLE: __sofuu_ui_kit_build is not installed (run with --ui or an embedded libsofuu)'
      );
      missing.code = 'E_KIT_UNAVAILABLE';
      throw missing;
    }
    var theme = (typeof u.theme === 'function') ? u.theme() : 'light';
    var raw = fn(widget, JSON.stringify(props || {}), theme);
    var out = JSON.parse(raw);
    if (out && out.error) {
      var err = new Error(out.error.message || out.error.code);
      err.code = out.error.code;
      throw err;
    }
    return out;
  }

  function adopt(widget, props, handlers) {
    var out = build(widget, props);
    return u.adopt(out.node, handlers || {});
  }

  function bodyOf(body) {
    if (Array.isArray(body)) return body.map(unwrap).filter(Boolean);
    return unwrap(body);
  }

  function actionsOf(actions) {
    return (actions || []).map(function (a) {
      return { label: a.label, tone: a.tone, width: a.width };
    });
  }

  /* ── Card ──────────────────────────────────────────────────────── */
  kit.Card = function (id, body, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.body = bodyOf(body);
    return adopt('card', p, {});
  };

  /* ── ListTile ──────────────────────────────────────────────────── */
  kit.ListTile = function (id, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.leading = unwrap(o.leading);
    p.trailing = unwrap(o.trailing);
    var handlers = {};
    handlers[id] = { onClick: o.onClick };
    return adopt('list_tile', p, handlers);
  };

  /* ── Badge ─────────────────────────────────────────────────────── */
  kit.Badge = function (id, text, opts) {
    var p = merge({ id: id }, opts || {});
    p.text = String(text === undefined || text === null ? '' : text);
    return adopt('badge', p, {});
  };

  /* ── Chip ──────────────────────────────────────────────────────── */
  kit.Chip = function (id, text, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.text = String(text === undefined || text === null ? '' : text);
    var handlers = {};
    handlers[id] = { onClick: o.onClick };
    return adopt('chip', p, handlers);
  };

  /* ── Avatar ────────────────────────────────────────────────────── */
  kit.Avatar = function (id, opts) {
    return adopt('avatar', merge({ id: id }, opts || {}), {});
  };

  /* ── Dialog ────────────────────────────────────────────────────── */
  kit.Dialog = function (id, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.body = bodyOf(o.body);
    p.actions = actionsOf(o.actions);
    var handlers = {};
    handlers[id] = { onClick: o.onDismiss };
    (o.actions || []).forEach(function (a, i) {
      handlers[id + '_act' + i] = { onClick: a.onClick };
    });
    return adopt('dialog', p, handlers);
  };

  /* ── Toast ─────────────────────────────────────────────────────── */
  kit.Toast = function (id, text, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.text = String(text === undefined || text === null ? '' : text);
    var n = adopt('toast', p, {});
    if (o.duration !== undefined && typeof setTimeout === 'function' && n.toNode().visible) {
      setTimeout(function () { n.setVisible(false); }, Math.max(0, Number(o.duration)));
    }
    return n;
  };

  /* ── Sheet / bottom sheet ──────────────────────────────────────── */
  kit.Sheet = function (id, body, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.body = bodyOf(body);
    var handlers = {};
    handlers[id] = { onClick: o.onDismiss };
    return adopt('sheet', p, handlers);
  };

  /* ── Accordion ─────────────────────────────────────────────────── */
  kit.Accordion = function (id, items, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.items = (items || []).map(function (it) {
      return {
        title: it.title,
        open: !!it.open,
        body: bodyOf(it.body),
      };
    });
    var handlers = {};
    (items || []).forEach(function (it, i) {
      handlers[id + '_item' + i] = { onChange: it.onChange };
    });
    return adopt('accordion', p, handlers);
  };

  /* ── Bottom navigation ─────────────────────────────────────────── */
  kit.BottomNav = function (id, items, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.items = (items || []).map(function (it) {
      return { icon: it.icon, label: it.label };
    });
    var handlers = {};
    (items || []).forEach(function (it, i) {
      handlers[id + '_tab' + i] = {
        onClick: function (ev) {
          if (o.onChange) o.onChange(i, it, ev);
        },
      };
    });
    return adopt('bottom_nav', p, handlers);
  };

  /* ── Sidebar ───────────────────────────────────────────────────── */
  kit.Sidebar = function (id, items, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.items = (items || []).map(function (it) {
      return {
        icon: it.icon,
        label: it.label,
        active: !!it.active,
        badge: unwrap(it.badge),
      };
    });
    var handlers = {};
    (items || []).forEach(function (it, i) {
      handlers[id + '_item' + i] = {
        onClick: function (ev) {
          if (o.onSelect) o.onSelect(i, it, ev);
        },
      };
    });
    return adopt('sidebar', p, handlers);
  };

  /* ── AppBar ────────────────────────────────────────────────────── */
  kit.AppBar = function (id, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.leading = unwrap(o.leading);
    p.actions = (o.actions || []).map(unwrap).filter(Boolean);
    var handlers = {};
    handlers[id + '_back'] = { onClick: o.onBack };
    return adopt('app_bar', p, handlers);
  };

  /* ── Checkbox / Radio ──────────────────────────────────────────── */
  kit.Checkbox = function (id, labelText, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.label = labelText;
    var handlers = {};
    handlers[id] = { onChange: o.onChange };
    return adopt('checkbox', p, handlers);
  };

  kit.Radio = function (id, labelText, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.label = labelText;
    var handlers = {};
    handlers[id] = { onChange: o.onChange };
    return adopt('radio', p, handlers);
  };

  /* ── Slider ────────────────────────────────────────────────────── */
  kit.Slider = function (id, opts) {
    var o = opts || {};
    var handlers = {};
    handlers[id] = { onChange: o.onChange };
    return adopt('slider', merge({ id: id }, o), handlers);
  };

  kit.RangeSlider = function (id, opts) {
    var o = opts || {};
    var handlers = {};
    handlers[id] = { onChange: o.onChange };
    return adopt('range_slider', merge({ id: id }, o), handlers);
  };

  /* ── Progress ──────────────────────────────────────────────────── */
  kit.Progress = function (id, opts) {
    return adopt('progress', merge({ id: id }, opts || {}), {});
  };

  /* Indeterminate spinner: a circular ring that sweeps while mounted. */
  kit.Spinner = function (id, opts) {
    var o = opts || {};
    return adopt('spinner', {
      id: id,
      tone: o.tone || 'info',
      size: o.size || 24,
    }, {});
  };

  /* ── Select (dropdown) ─────────────────────────────────────────── */
  kit.Select = function (id, options, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.options = (options || []).map(function (it) {
      return { label: it.label, value: it.value };
    });
    p.active = o.active;
    var handlers = {};
    handlers[id] = { onChange: o.onChange };
    return adopt('select', p, handlers);
  };

  /* ── Skeleton ──────────────────────────────────────────────────── */
  kit.Skeleton = function (id, opts) {
    return adopt('skeleton', merge({ id: id }, opts || {}), {});
  };

  /* ── AdaptiveShell ─────────────────────────────────────────────── */
  kit.breakpoint = function (width) {
    var w = Number(width || 0);
    if (w < 680) return 'mobile';
    if (w < 1080) return 'tablet';
    return 'desktop';
  };

  kit.AdaptiveShell = function (id, opts) {
    var o = opts || {};
    var p = merge({ id: id }, o);
    p.mode = o.mode || kit.breakpoint(o.width);
    p.appBar = unwrap(o.appBar);
    p.body = bodyOf(o.body);
    p.bottomNav = unwrap(o.bottomNav);
    p.rail = unwrap(o.rail);
    p.sidebar = unwrap(o.sidebar);
    p.actions = (o.actions || []).map(unwrap).filter(Boolean);
    var handlers = {};
    handlers[id + '_appbar_back'] = { onClick: o.onBack };
    (o.tabs || []).forEach(function (t, i) {
      handlers[id + '_rail_item' + i] = {
        onClick: function (ev) { if (o.onSelect) o.onSelect(i, t, ev); },
      };
    });
    (o.nav || []).forEach(function (it, i) {
      handlers[id + '_side_item' + i] = {
        onClick: function (ev) { if (o.onSelect) o.onSelect(i, it, ev); },
      };
    });
    return adopt('adaptive_shell', p, handlers);
  };

  /* Design-token introspection. The authoritative palette lives in
   * `crates/sofuu-ui/src/kit/style.rs`; this mirror is read-only metadata for
   * user code and never drives layout. */
  kit.tokens = {
    tones: {
      neutral: 0x64748b, info: 0x3b82f6, ok: 0x22c55e, warn: 0xf59e0b,
      danger: 0xef4444, accent: 0x3b82f6, violet: 0x8b5cf6,
    },
    color: function (rgb, alpha) {
      var a = (alpha === undefined) ? 255 : alpha;
      return (((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff) |
        ((a & 0xff) << 24)) >>> 0;
    },
    tone: function (name, alpha) {
      var t = kit.tokens.tones[name] || kit.tokens.tones.neutral;
      return kit.tokens.color(t, alpha);
    },
    radius: function (r) {
      if (r === undefined) return [14, 14, 14, 14];
      if (typeof r === 'number') return [r, r, r, r];
      if (Array.isArray(r) && r.length === 4) return r;
      if (Array.isArray(r) && r.length === 2) return [r[0], r[0], r[1], r[1]];
      return [14, 14, 14, 14];
    },
    modes: ['mobile', 'tablet', 'desktop'],
  };

  sofuu.uiKit = kit;
})();
