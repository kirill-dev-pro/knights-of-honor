module a_march;

int main(CArmy *pArmy, long x, long y)
{
  long res = 0;
  TSL3DPoint pt; pt.x = x; pt.y = y;
  while (res < MSR_ARRIVED)  {
    res = pArmy->MoveTowardsPt(this, &pt, 0, 0/*500*/, (long *) 0);
  }  
  return 0;
};
