# Generates the C++ (override) signatures of IXStoreImpl..6 from the IDL, with FIXME stubs.
import re, sys
idl = open(sys.argv[1]).read()
custom = set(sys.argv[2].split(',')) if len(sys.argv) > 2 else set()
out = []
for m in re.finditer(r'interface (IXStoreImpl\d?) : \w+\s*\{(.*?)\n\}', idl, re.S):
    out.append(f'\n    // ------------------------------------------------------------ {m.group(1)}\n')
    for line in m.group(2).strip().splitlines():
        line = line.strip()
        mm = re.match(r'(\w+)\s+(\w+)\((.*)\);$', line)
        if not mm: continue
        ret, name, params = mm.groups()
        if name in custom:
            out.append(f'    // {name}: by hand\n'); continue
        ps = []
        for p in [x for x in re.split(r',(?![^\[]*\])', params) if x.strip()]:
            p = re.sub(r'(\w+)\[\*\]\s*$', r'*\1', p)
            p = re.sub(r'\[[^\]]*\]', '', p).strip()
            ps.append(p)
        names = [re.findall(r'\w+$', p)[0] for p in ps]
        sig = ', '.join(ps)
        # Only pointers and handles (the logger already prints the function name)
        ptrs = [n for n, p in zip(names, ps) if '*' in p or re.search(r'Handle\b', p)]
        fmt = ', '.join(f'{n} %p' for n in ptrs)
        args = ''.join(f', {n}' for n in ptrs)
        body_ret = {'HRESULT': 'return E_NOTIMPL;', 'BOOLEAN': 'return FALSE;', 'void': ''}[ret]
        msg = f'FIXME( "{fmt} stub!\\n"{args} );' if ptrs else 'FIXME( "stub!\\n" );'
        out.append(f'    {ret} WINAPI {name}( {sig} ) override\n    {{\n        {msg}\n' + (f'        {body_ret}\n' if body_ret else '') + '    }\n\n')
print(''.join(out))
