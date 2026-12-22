module sq_move;

int main(CSquad *self, long x, long y, long z, long lRange)
{
  long res = 99;
  TSL3DPoint pt; pt.x = x; pt.y = y; pt.z = z;
  self->SetEnemy(0);
  self->SetUnitsScript("u_march");
  while (666) {
    res = self->MoveTowardsPt(this, &pt, lRange, 500, (long *) 0);
    if (res >= MSR_ARRIVED)
      break;
  }
  return 0;
};
