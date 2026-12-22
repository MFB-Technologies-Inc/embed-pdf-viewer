# CU-C8 fix round 1, M1: the probe d1-frames.sh puts at the start of headlines() (see there).
import sys
p = sys.argv[1]; s = open(p).read()
old = "const headlines = async (tab: Page): Promise<{ inspector: Headline; panel: Headline }> => {\n"
assert s.count(old) == 1
probe = """  {
    const seen = await tab.evaluate(async (selector) => {
      const start = performance.now();
      const signature = window.element.viewer.get('signature');
      const pendingAtStart = signature.hasPendingVerdicts();
      const root = window.element.shadowRoot!;
      const panelOpen = !!root.querySelector('[data-epdf-signature-headline]') || root.textContent?.includes('Validating');
      let frames = 0;
      while (!root.querySelector(selector) && performance.now() - start < 5000) {
        await new Promise((done) => requestAnimationFrame(done));
        frames++;
      }
      return { ms: Math.round(performance.now() - start), frames, pendingAtStart, panelOpen,
        shown: !!root.querySelector(selector), validating: !!root.textContent?.includes('Validating') };
    }, 'li span[data-epdf-signature-headline]');
    console.log('CU-C8 probe ' + expect.getState().currentTestName + ' ' + JSON.stringify(seen));
  }
"""
s = s.replace(old, old + probe)
open(p, 'w').write(s)
