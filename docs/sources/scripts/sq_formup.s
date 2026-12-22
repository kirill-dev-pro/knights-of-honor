module sq_formup;

int main(CSquad *self, long x, long y, long z)
{
  long res = 99;
  TSL3DPoint pt; pt.x = x; pt.y = y; pt.z = z;
  self->SetEnemy(0);
  self->SetUnitsScript("u_march");
  self->SetStatusID(SQ_MARCHING);
  while (666) {
    res = self->MoveTowardsPt(this, &pt, 0, 500, (long *) 0);
    if (res > MSR_ARRIVED)
      return 0;
    if (res == MSR_ARRIVED)
      break;
  }
  self->FormUp();
  return 0;
};
