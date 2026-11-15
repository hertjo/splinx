from splinx import draw as sx

with sx.doc("get-started-home-and-templates", 506, 200):
    s = sx.session()
    info = s.ex("template.list")
    print([t["id"] for t in info["templates"]])      # fourier, results, two-panel, pipeline, …
    print([l["id"] for l in info["looks"]])          # splinx, nature, ink, night, pastel

    # the Two panels template in the Ink look, as a new document (the one this figure exports)
    s.ex("template.new", template="two-panel", look="ink")
    # keep it as one of your own templates: it shows under Yours on the Home screen
    saved = s.ex("template.save", name="Lab two-panel")
    print(saved["path"])                             # …/Templates/Lab two-panel.sxtemplate
