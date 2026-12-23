# 5000 rows: the pages, the heads and every row are there, and the peak memory.
import subprocess, sys, time
import pypdfium2 as pdfium
rows = "".join(f"<tr><td>{i}</td><td>Item {i}</td><td>{i%97}</td><td>{i*13}</td></tr>" for i in range(1, 5001))
open("long.html", "w", encoding="utf-8").write(
    "<meta charset=utf-8><style>table{width:100%;border-collapse:collapse}td,th{border:1px solid #999;padding:4px}</style>"
    f"<h1>Report</h1><table><thead><tr><th>No</th><th>Name</th><th>Qty</th><th>Amount</th></tr></thead><tbody>{rows}</tbody></table><p>The end</p>")
t = time.time()
subprocess.run(["fuwafuwapdf", "-q", "long.html", "long.pdf"], check=True)
dt = time.time() - t
pdf = pdfium.PdfDocument("long.pdf")
seen, heads = [], 0
for p in pdf:
    w = p.get_textpage().get_text_range().split()
    heads += "Amount" in w
    seen += [int(w[i + 1]) for i in range(len(w) - 1) if w[i] == "Item"]
assert sorted(seen) == list(range(1, 5001)), len(seen)
assert heads >= len(pdf) - 1, (heads, len(pdf))
mem = "n/a"
if sys.platform != "win32":
    import resource
    m = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    mem = f"{m / (1048576 if sys.platform == 'darwin' else 1024):.0f} MB"
print(f"LONG ok pages={len(pdf)} time={dt:.2f}s peak={mem}")
