# Generates a complete .cpp (classes + QueryInterface + stubs) for C++ xgameruntime modules that were only
# stubs in the C version. Each method's return value is copied from the C code, so behavior stays identical.
#
# usage: module_from_idl.py <idl> <c_legacy> <component> Class:IFace1,IFace2,...:variable [Class:...]
#   e.g.: module_from_idl.py include/xgameui.idl .../xgameui.c XGameUI XGameUiImpl:IXGameUiImpl,IXGameUiImpl2,IXGameUiImpl3,IXGameUiImpl4:x_game_ui_impl
import re, sys

idl_path, c_path, componente = sys.argv[1:4]
specs = [s.split(':') for s in sys.argv[4:]]
idl = open(idl_path).read()
csrc = open(c_path).read()

LICENCIA = '''/*
 * Xbox Game runtime Library
 *  GDK Component: System API -> {comp}
 *
 * C++ port of the C xgameruntime (Xodus fork). Generated with tools/module_from_idl.py:
 * the methods are stubs that return the same values as the C version. Strive does not use this module.
 *
 * This library is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Lesser General Public
 * License as published by the Free Software Foundation; either
 * version 2.1 of the License, or (at your option) any later version.
 *
 * This library is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public
 * License along with this library; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301, USA
 */

#include "../private.h"

#include <atomic>
'''


def metodos(iface):
    m = re.search(r'interface ' + iface + r' : \w+\s*\{(.*?)\n\}', idl, re.S)
    if not m:
        sys.exit(f'{iface} not found in {idl_path}')
    for line in m.group(1).strip().splitlines():
        mm = re.match(r'(\w+)\s+(\w+)\((.*)\);$', line.strip())
        if mm:
            yield mm.groups()


def retorno_c(name, ret):
    """First return in the body of the C function that implements <name>."""
    m = re.search(r'WINAPI\s+(?:\w+_)?' + re.escape(name) + r'\s*\(.*?\)\s*\{(.*?)\n\}', csrc, re.S)
    if not m:
        sys.exit(f'{name} not found in {c_path}')
    body = m.group(1)
    if re.sub(r'(FIXME|WARN|TRACE)\s*\(.*?\);', '', body, flags=re.S).strip() not in ('',) and \
       not re.fullmatch(r'\s*return [^;]+;\s*', re.sub(r'(FIXME|WARN|TRACE)\s*\(.*?\);', '', body, flags=re.S)):
        sys.exit(f'{name}: the C body does more than a stub, port it by hand')
    r = re.search(r'return ([^;]+);', body)
    if ret == 'void':
        return None
    if not r:
        sys.exit(f'{name}: no return in the C code')
    v = r.group(1).strip()
    # In C++ the IDL enums are 'enum class': Type_Value -> Type::Value
    return re.sub(r'^(' + re.escape(ret) + r')_(\w+)$', r'\1::\2', v)


def firma(params):
    ps = []
    for p in [x for x in re.split(r',(?![^\[]*\])', params) if x.strip()]:
        p = re.sub(r'(\w+)\[\*\]\s*$', r'*\1', p)
        p = re.sub(r'\[[^\]]*\]', '', p).strip()
        if p != 'void':
            ps.append(p)
    return ps


out = [LICENCIA.format(comp=componente)]
for clase, ifaces, var in specs:
    ifaces = ifaces.split(',')
    top = ifaces[-1]
    conds = ' ||\n             '.join(['iid == __uuidof( IUnknown )'] + [f'iid == __uuidof( {i} )' for i in ifaces])
    out.append(f'''
class {clase} :
    public {top}
{{
public:
    HRESULT WINAPI QueryInterface( REFIID iid, void **out ) noexcept override
    {{
        TRACE( "iface %p, iid %s, out %p.\\n", this, debugstr_guid( &iid ), out );

        if (!out) return E_POINTER;
        *out = nullptr;

        if ( {conds} )
        {{
            AddRef();
            *out = static_cast<{top} *>(this);
            return S_OK;
        }}

        FIXME( "%s not implemented, returning E_NOINTERFACE.\\n", debugstr_guid( &iid ) );
        return E_NOINTERFACE;
    }}

    ULONG WINAPI AddRef() noexcept override
    {{
        ULONG curr = static_cast<ULONG>(++ref);
        TRACE( "iface %p increasing refcount to %lu.\\n", this, curr );
        return curr;
    }}

    ULONG WINAPI Release() noexcept override
    {{
        ULONG curr = static_cast<ULONG>(--ref);
        TRACE( "iface %p decreasing refcount to %lu.\\n", this, curr );
        // Polymorphic classes should not be deleted.
        return curr;
    }}
''')
    for iface in ifaces:
        out.append(f'\n    // ------------------------------------------------------------ {iface}\n\n')
        for ret, name, params in metodos(iface):
            ps = firma(params)
            names = [re.findall(r'\w+$', p)[0] for p in ps]
            ptrs = [n for n, p in zip(names, ps) if '*' in p or re.search(r'Handle\b', p)]
            fmt = ', '.join(f'{n} %p' for n in ptrs)
            args = ''.join(f', {n}' for n in ptrs)
            pad = name.startswith('__PADDING')
            if pad:
                msg = 'WARN( "padding function called! It\'s unknown what this function does.\\n" );'
            else:
                msg = f'FIXME( "{fmt} stub!\\n"{args} );' if ptrs else 'FIXME( "stub!\\n" );'
            r = retorno_c(name, ret)
            body = f'        {msg}\n' + (f'        return {r};\n' if r is not None else '')
            out.append(f'    {ret} WINAPI {name}( {", ".join(ps)} ) override\n    {{\n{body}    }}\n\n')
    out.append(f'''private:
    std::atomic_long ref{{ 1 }};
}};

static {clase} g_{var.removesuffix('_impl')};

{top} *{var} = static_cast<{top} *>(&g_{var.removesuffix('_impl')});
''')
print(''.join(out), end='')
