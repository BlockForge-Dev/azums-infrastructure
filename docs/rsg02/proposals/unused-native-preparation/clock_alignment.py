"""Wait for a small client/server clock offset without extending authority."""
import time


def align(issued_epoch, expires_epoch, *, clock=time.time, monotonic=time.monotonic, sleep=time.sleep, maximum_wait=30):
    if type(issued_epoch) is not int or type(expires_epoch) is not int or not 0<expires_epoch-issued_epoch<=900:
        raise ValueError('Exact bounded server window required')
    before=clock();started=monotonic()
    if issued_epoch+1-before>maximum_wait:
        raise ValueError('Client clock lag exceeds preflight bound; do not arm')
    while clock()<issued_epoch+1:
        if monotonic()-started>=maximum_wait:
            raise TimeoutError('Client clock did not align; expiry remains unchanged')
        sleep(min(.1,max(.001,issued_epoch+1-clock())))
    after=clock()
    if after>=expires_epoch-360:
        raise ValueError('Original dispatch margin is unavailable; do not arm')
    return {'issued_epoch':issued_epoch,'expires_epoch':expires_epoch,'client_epoch_before':before,
            'client_epoch_after':after,'waited_seconds':round(monotonic()-started,3),'expiry_extended':False}
