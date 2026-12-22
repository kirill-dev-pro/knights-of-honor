module a_camp;

int main(CArmy *pArmy, long x, long y, long bFortify)
{
  long res = 0;
  TSL3DPoint pt; pt.x = x; pt.y = y;
  while (res < MSR_ARRIVED)  {
    res = pArmy->MoveTowardsPt(this, &pt, 0, 0/*500*/, (long *) 0);
  }  
  if (res != MSR_ARRIVED)
  {
    breakpoint;
    return 0;
  }
  pArmy->Camp(x, y, bFortify);  
  return 0;
};
