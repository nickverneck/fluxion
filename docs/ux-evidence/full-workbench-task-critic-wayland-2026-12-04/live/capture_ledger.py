import time, task_driver as d

d.click_action('Show Results view'); time.sleep(.15)
r=d.exact('Show Results view'); r.grab_focus(); d.send_key('END'); time.sleep(.25)
d.snap('ledger-bottom-state'); d.screenshot('ledger-bottom-1256x756',1256,756)
for i in (1,2,3):
    b=d.exact('Scroll Results upward')
    d.click_action('Scroll Results upward')
    time.sleep(.2)
    d.snap(f'ledger-up-{i}-state')
    d.save_relevant(f'ledger-up-{i}-relevant')
    d.screenshot(f'ledger-up-{i}-1256x756',1256,756)
