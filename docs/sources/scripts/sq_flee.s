module sq_flee;

int main(CSquad *self, long x, long y)
{
  long res = 99;
  TSL3DPoint pt; pt.x = x; pt.y = y; pt.z = 0;
  self->SetEnemy(0);
  self->SetUnitsScript("u_march");
  if (!x && !y) {
    this->Sleep(3000);
  } else {
    while (666) {
      res = self->MoveTowardsPt(this, &pt, 0, 1000, (long *) 0);
      if (res >= MSR_ARRIVED)
        break;
    }
  }
  self->Fled();
  return 0;
};
